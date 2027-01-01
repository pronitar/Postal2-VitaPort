/* Frame worker state and admission policy. Scene thread owns policy and
   counters. Workers own their results until publishing them with release. */
#ifndef P2_SCHEDULER_015_H
#define P2_SCHEDULER_015_H
#include <psp2/kernel/cpu.h>

enum {
    SCHED015_IDLE, SCHED015_QUEUED, SCHED015_RUNNING, SCHED015_READY, SCHED015_STOPPED
};
enum {
    SCHED015_BASE = SCE_KERNEL_CPU_MASK_USER_1 | SCE_KERNEL_CPU_MASK_USER_2,
    SCHED015_ALL = SCE_KERNEL_CPU_MASK_USER_ALL,
    SCHED019_SKIN_CPU = SCE_KERNEL_CPU_MASK_USER_0,
    SCHED015_WINDOW = 64
};

static inline unsigned sched015_state(const unsigned *slot){
    return __atomic_load_n(slot,__ATOMIC_ACQUIRE);
}
static inline int sched015_busy(unsigned state){
    return state==SCHED015_QUEUED||state==SCHED015_RUNNING;
}
static inline int sched015_change(unsigned *slot,unsigned from,unsigned to){
    return __atomic_compare_exchange_n(slot,&from,to,0,__ATOMIC_ACQ_REL,__ATOMIC_ACQUIRE);
}
static inline void sched015_release(unsigned *slot,unsigned state){
    __atomic_store_n(slot,state,__ATOMIC_RELEASE);
}
static int sched015_submit(unsigned *slot,unsigned from,int sem){
    if(!sched015_change(slot,from,SCHED015_QUEUED))return 0;
    if(sceKernelSignalSema(sem,1)>=0)return 1;
    /* A pending token may already have handed this input to the worker.
       Only a still-queued input is ours to cancel. */
    return !sched015_change(slot,SCHED015_QUEUED,SCHED015_IDLE);
}

typedef struct {
    unsigned sent,used,late,busy;
#if P2_DEV29
    unsigned stale;
#endif
} SceneWork015;
typedef struct {
    unsigned pressure,quiet,hot;
    int extra;
} CullPolicy015;
typedef struct {
    int mask,affinity_error;
} WorkerMask015;

static SceneWork015 cull_work015;
static CullPolicy015 cull_policy015;
static WorkerMask015 skin_mask015,cull_mask015;
/* Only the scene thread owns these per-window counters and policy. */
static struct {
    unsigned sent, late, cancelled, running;
} skin_window019;
typedef struct {
    unsigned good, bad, cooldown;
    int dedicated;
} SkinPolicy019;
static SkinPolicy019 skin_policy019;
static int skin_original_mask019;
static int skin_restore019,skin_retry019;
#if P2_DEV29
static SceneWork015 skin_work015;
#endif

static int sched015_start_thread(const char *name,SceKernelThreadEntry func,unsigned stack,int mask){
    int tid=sceKernelCreateThread(name,func,0x10000110,stack,0,mask,NULL);
    if(tid<0)return tid;
    int result=sceKernelStartThread(tid,0,NULL);
    if(result<0){
        sceKernelDeleteThread(tid);
        return result;
    }
    return tid;
}

static int sched015_new_thread(const char *name,SceKernelThreadEntry func,
                              unsigned stack,int mask,WorkerMask015 *worker){
    int tid=sched015_start_thread(name,func,stack,mask);
    if(tid<0&&mask!=SCHED015_BASE){
        worker->affinity_error=tid;
        mask=SCHED015_BASE;
        tid=sched015_start_thread(name,func,stack,mask);
    }
    if(tid<0)return tid;
    int actual=sceKernelGetThreadCpuAffinityMask(tid);
    worker->mask=actual==SCHED015_BASE||actual==SCHED015_ALL?actual:mask;
    return tid;
}

static void sched015_cull_affinity(int tid){
    const int mask=cull_policy015.extra?SCHED015_ALL:SCHED015_BASE;
    if(cull_mask015.affinity_error||cull_mask015.mask==mask)return;
    int rc=sceKernelChangeThreadCpuAffinityMask(tid,mask);
    if(rc<0){
        cull_mask015.affinity_error=rc;
        return;
    }
    int actual=sceKernelGetThreadCpuAffinityMask(tid);
    if(actual==mask){
        cull_mask015.mask=mask;
        return;
    }
    /* A rejected readback disables further changes. Try the old mask. */
    cull_mask015.affinity_error=actual<0?actual:-1;
    if(actual==SCHED015_BASE||actual==SCHED015_ALL)cull_mask015.mask=actual;
    if(actual!=SCHED015_BASE&&
       sceKernelChangeThreadCpuAffinityMask(tid,SCHED015_BASE)>=0&&
       sceKernelGetThreadCpuAffinityMask(tid)==SCHED015_BASE)cull_mask015.mask=SCHED015_BASE;
}

static void sched019_update_skin(SkinPolicy019 *policy,int cpu0,unsigned sent,unsigned late){
    const int missed=sent>=8&&late>=2&&late*8>=sent;
    if(cpu0<=0){
        *policy=(SkinPolicy019){.cooldown=4};
        return;
    }
    if(policy->dedicated){
        if(cpu0>=75||missed){
            if(++policy->bad>=2)*policy=(SkinPolicy019){.cooldown=4};
        }else policy->bad=0;
        return;
    }
    if(policy->cooldown){
        --policy->cooldown;
        return;
    }
    if(cpu0<=25&&sent>=8){
        if(++policy->good>=2)policy->dedicated=1;
    }else policy->good=0;
}

/* Use the existing system sample. All three user CPUs must be present in
   one mask encoding. Reject absent, inconsistent or placeholder counters. */
static int sched019_skin_cpu0(const SceKernelSystemInfo *old,
                             const SceKernelSystemInfo *current,uint64_t span){
    const unsigned active=old->activeCpuMask&current->activeCpuMask;
    if((active&SCHED015_ALL)!=SCHED015_ALL&&(active&7u)!=7u)return -1;
    int busy[3];
    for(unsigned i=0;i<3;i++){
        uint64_t a=old->cpuInfo[i].idleClock,b=current->cpuInfo[i].idleClock;
        if(b<a||b-a>span)return -1;
        busy[i]=(int)(100-100*(b-a)/span);
    }
    if(!busy[0]||(busy[0]==busy[1]&&busy[0]==busy[2]))return -1;
    return busy[0];
}

static void sched019_restore_skin(int tid){
    sceKernelChangeThreadCpuAffinityMask(tid,skin_original_mask019);
    const int actual=sceKernelGetThreadCpuAffinityMask(tid);
    skin_mask015.mask=actual<0?0:actual;
    skin_restore019=actual!=skin_original_mask019;
    skin_retry019=0;
}

/* Called by the scene only while the worker has no submitted snapshot. */
static void sched019_skin_affinity(int tid){
    if(skin_mask015.affinity_error){
        if(skin_restore019&&skin_retry019)sched019_restore_skin(tid);
        return;
    }
    if(skin_original_mask019!=SCHED015_ALL)return;
    const int target=skin_policy019.dedicated?SCHED019_SKIN_CPU:skin_original_mask019;
    if(skin_mask015.mask==target)return;
    const int result=sceKernelChangeThreadCpuAffinityMask(tid,target);
    const int actual=sceKernelGetThreadCpuAffinityMask(tid);
    if(result==0&&actual==target){
        skin_mask015.mask=actual;
        return;
    }
    skin_mask015.affinity_error=result<0?result:actual<0?actual:-1;
    if(actual==skin_original_mask019){
        skin_mask015.mask=actual;
        return;
    }
    sched019_restore_skin(tid);
}

static void sched015_update(CullPolicy015 *policy,const SceneWork015 *work,int cpu0){
    const unsigned missed=work->late+work->busy;
    const int pressure=missed>=2&&missed*8>=work->sent;
    if(pressure){
        if(policy->pressure<2)++policy->pressure;
        policy->quiet=0;
    }else{
        policy->pressure=0;
        if(policy->quiet<3)++policy->quiet;
    }
    if(cpu0>=85){
        if(policy->hot<2)++policy->hot;
    }else policy->hot=0;

    if(policy->extra){
        if(policy->quiet>=3||policy->hot>=2)policy->extra=0;
    }else if(policy->pressure>=2&&(cpu0<0||cpu0<=65))policy->extra=1;
}

static int sched015_cpu0(const SceKernelSystemInfo *old,const SceKernelSystemInfo *current,
                        uint64_t span){
    int busy[3]={-1,-1,-1};
    for(unsigned i=0;i<3;i++){
        if(!(old->activeCpuMask&current->activeCpuMask&((1u<<i)|(0x10000u<<i))))continue;
        uint64_t a=old->cpuInfo[i].idleClock,b=current->cpuInfo[i].idleClock;
        if(b>=a&&b-a<=span)busy[i]=(int)(100-100*(b-a)/span);
    }
    /* Some emulators return the same fully idle/busy reading for every core. */
    if(busy[0]==busy[1]&&busy[0]==busy[2]&&(busy[0]==0||busy[0]==100))return -1;
    return busy[0];
}

#if P2_DEV29
typedef struct {
    uint64_t clocks;
    int tid,migrations;
} ThreadSample015;
static ThreadSample015 scene_threads015[3];

static void sched015_thread(unsigned window,unsigned index,const char *role,int tid){
    ThreadSample015 *old=scene_threads015+index;
    if(tid<=0){
        old->tid=0;
        return;
    }
    SceKernelThreadInfo info={.size=sizeof info};
    int result=sceKernelGetThreadInfo(tid,&info);
    long long delta=-1;
    int migrations=-1;
    if(result==0){
        if(tid==old->tid&&info.runClocks>=old->clocks&&info.runClocks-old->clocks<=INT64_MAX)
            delta=(long long)(info.runClocks-old->clocks);
        if(tid==old->tid&&old->migrations>=0&&info.changeCpuCount>=old->migrations)
            migrations=info.changeCpuCount-old->migrations;
        *old=(ThreadSample015){info.runClocks,tid,info.changeCpuCount};
    }else old->tid=0;
    if(!window)return;
    char line[180];
    snprintf(line,sizeof line,
        "THREAD015 window=%u role=%s tid=%d run_clocks=%lld cpu=%d last_cpu=%d mask=0x%x migrations=%d",
        window,role,tid,delta,result==0?info.currentCpuId:-1,result==0?info.lastExecutedCpuId:-1,
        result==0?(unsigned)info.currentCpuAffinityMask:0u,migrations);
    runtime_console_line(line);
}

static void sched015_threads(unsigned window,int skin,int cull){
    sched015_thread(window,0,"main",sceKernelGetThreadId());
    sched015_thread(window,1,"skin",skin);
    sched015_thread(window,2,"cull",cull);
}

static void sched015_report(unsigned frame,uint64_t span,int cpu0,int skin,int cull){
    unsigned window=frame/SCHED015_WINDOW;
    char line[420];
    snprintf(line,sizeof line,
        "SCHED015 window=%u frame=%u span_us=%llu cpu0_pct=%d skin_mask=0x%x cull_mask=0x%x "
        "skin_sent=%u skin_used=%u skin_late=%u skin_busy=%u "
        "cull_sent=%u cull_used=%u cull_late=%u cull_busy=%u cull_stale=%u skin_affinity_rc=%d cull_affinity_rc=%d",
        window,frame,(unsigned long long)span,cpu0,(unsigned)skin_mask015.mask,(unsigned)cull_mask015.mask,
        skin_work015.sent,skin_work015.used,skin_work015.late,skin_work015.busy,
        cull_work015.sent,cull_work015.used,cull_work015.late,cull_work015.busy,cull_work015.stale,
        skin_mask015.affinity_error,cull_mask015.affinity_error);
    runtime_console_line(line);
    snprintf(line,sizeof line,
        "SKIN019 window=%u request_cpu0=%d confirmed_mask=0x%x original_mask=0x%x "
        "sent=%u late=%u cancelled=%u running=%u",
        window,skin_policy019.dedicated,(unsigned)skin_mask015.mask,(unsigned)skin_original_mask019,
        skin_window019.sent,skin_window019.late,skin_window019.cancelled,skin_window019.running);
    runtime_console_line(line);
    sched015_threads(window,skin,cull);
    skin_work015=(SceneWork015){0};
}
#endif

static void sched015_tick(int skin,int cull){
    static unsigned frame;
    static uint64_t previous_time;
    static SceKernelSystemInfo previous_cpu;
    static int previous_valid;
    if(frame++%SCHED015_WINDOW)return;
    const uint64_t now=sceKernelGetProcessTimeWide();
    SceKernelSystemInfo current={.size=sizeof current};
    const int valid=sceKernelGetSystemInfo(&current)==0;
    if(previous_time&&now>previous_time){
        uint64_t span=now-previous_time;
        int cpu0=span<=15000000&&valid&&previous_valid?sched015_cpu0(&previous_cpu,&current,span):-1;
        const int skin_cpu0=span<=15000000&&valid&&previous_valid?
            sched019_skin_cpu0(&previous_cpu,&current,span):-1;
        sched019_update_skin(&skin_policy019,skin_cpu0,skin_window019.sent,skin_window019.late);
        skin_retry019=1;
        if(span<=15000000)sched015_update(&cull_policy015,&cull_work015,cpu0);
        else cull_policy015=(CullPolicy015){0};
#if P2_DEV29
        sched015_report(frame-1,span,cpu0,skin,cull);
#endif
        memset(&skin_window019,0,sizeof skin_window019);
        cull_work015=(SceneWork015){0};
    }
#if P2_DEV29
    else sched015_threads(0,skin,cull);
#else
    (void)skin;
    (void)cull;
#endif
    if(valid)previous_cpu=current;
    previous_valid=valid;
    previous_time=now;
}
#endif
