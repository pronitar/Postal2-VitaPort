#include <stdint.h>
#include <stdio.h>
#include <malloc.h>
#include <string.h>
#include <psp2/ctrl.h>
#include <psp2/kernel/threadmgr.h>

#include "debugScreen.h"
#define DATA_ROOT_IMPLEMENTATION341
#include "data-root-5.0.h"


#include <stdatomic.h>
static FILE *runtime_log;
static atomic_flag busy513=ATOMIC_FLAG_INIT;
static void lock513(void){
    while(atomic_flag_test_and_set_explicit(&busy513,memory_order_acquire))sceKernelDelayThread(200);
}
static void unlock513(void){atomic_flag_clear_explicit(&busy513,memory_order_release);}
#include "memory-4.16.h"
static int screen_ready;

extern void scene_error(const char *);
void release_debug(void){
    lock513();
    if(screen_ready)psvDebugScreenFinish();
    screen_ready=0;
    unlock513();
}
int runtime_console_open(void) {
    if(!select_root341(ROOT341_OLD,ROOT341_ALT)){
        /* An empty installation still has the embedded font and the mode list. */
        selected341=ROOT52;classic51=0;retail422=0;
        snprintf(selected_game341,sizeof selected_game341,"%s/game",selected341);
        snprintf(selected_log341,sizeof selected_log341,"%s/errors-public.log",selected341);
    }
    return 1;
}
static int open_profile53(void){
    SceIoStat st={0};
    if(sceIoGetstat(selected_game341,&st)<0&&sceIoMkdir(selected_game341,0777)<0){
        snprintf(boot51.why[0],sizeof boot51.why[0],"Cannot create profile: %.126s",selected_game341);
        return 0;
    }
    if(sceIoGetstat(selected_game341,&st)<0||!SCE_S_ISDIR(st.st_mode)){

        snprintf(boot51.why[0],sizeof boot51.why[0],"Not a profile folder: %.126s",selected_game341);
        return 0;
    }
    return 1;
}

void runtime_console_line(const char *);

/* xPatch 3.1 changes both UE packages. Configuration alone may be left
   behind by a previous install. Match each retail header and build pair. */
int xpatch79e(void){
    if(boot_version51()!=5100)return -1;
    const char *root=root500();
    long game=inspect51(root,"System/Postal2Game.u",0);
    long engine=inspect51(root,"System/Engine.u",0);
    if(game==3945211 && engine==5068370)return 1;
    if(game==3912023 && engine==5101132)return 0;
    return -1;
}
int boot_start51(void){
    const char *roots[]={ROOT52,ROOT341_OLD "/Classic1337",ROOT341_OLD,ROOT341_ALT};
    char reasons[4][232]={{0}};
    int chosen=-1;
    for(int i=0;i<4;i++){
        if(boot_scan51(roots[i])){chosen=i;break;}
        snprintf(reasons[i],sizeof reasons[i],"BOOT53 skipped %s: %.159s",roots[i],boot_error51());
    }
    if(chosen<0){
        memset(&boot51,0,sizeof boot51);
        snprintf(boot51.why[0],sizeof boot51.why[0],"POSTAL 2 v5100 required at %s. Check game version and files.",ROOT52);
        return 0;
    }
    classic51=chosen==1;
    selected341=classic51?ROOT341_OLD:roots[chosen];
    retail422=1;
    snprintf(selected_game341,sizeof selected_game341,"%s/game",root500());
    snprintf(selected_log341,sizeof selected_log341,"%s/errors-public.log",selected341);
    if(!open_profile53())return 0;
    for(int i=0;i<chosen;i++)runtime_console_line(reasons[i]);
    runtime_console_line(boot_report51());
    runtime_console_line(root500());

    for(int i=1;i<=3;i++)if(*boot_detail51(i))runtime_console_line(boot_detail51(i));
    return 1;
}
void runtime_console_resume42(void) {}
void runtime_checkpoint31(const char *phase){ (void)phase; }
/* Keep ordinary telemetry off the filesystem, even if a DEV profile is present.
   Opening only for an error also avoids rotating DEV logs or keeping a stale root. */
void runtime_console_line(const char *line){
    if(!line)return;
    const int fatal=!strncmp(line,"ERROR",5)||!strncmp(line,"PANIC",5);
    if(!fatal && strncmp(line,"FAULT ",6) && !strstr(line," failed") &&
       !strstr(line," error") && !strstr(line," cannot ") && strcmp(line,"GXM framebuffer unavailable"))return;
    if(!strncmp(line,"FAULT ",6))line+=6;
    lock513();
    if(screen_ready){psvDebugScreenPuts(line);psvDebugScreenPuts("\n");}
    if(selected_log341[0]){
        FILE *out=fopen(selected_log341,"a");
        if(out){fputs(line,out);fputc('\n',out);fclose(out);}
    }
    const int show=fatal && !screen_ready;
    unlock513();
    if(show)scene_error(line);
}
extern void scene_clock_exit37(void);
void runtime_console_wait(void) {
    /* Restore owned clocks before waiting for input on a fatal error. */
    scene_clock_exit37();
    runtime_console_line("Press START to exit");

    lock513();
    if (runtime_log) {
        fclose(runtime_log);
        runtime_log = NULL;
    }
    unlock513();
    sceCtrlSetSamplingMode(SCE_CTRL_MODE_DIGITAL);
    SceCtrlData pad = {0};
    for (;;) {
        if (sceCtrlPeekBufferPositive(0, &pad, 1) > 0 && (pad.buttons & SCE_CTRL_START)) {
            break;
        }
        sceKernelDelayThread(33000);
    }
}





#include <strings.h>
#include <psp2/io/fcntl.h>
#include <psp2/io/dirent.h>
#include <psp2/kernel/sysmem.h>
static _Atomic unsigned arena514;
static unsigned aligned514(unsigned len){return (len+4095u)&~4095u;}
void map_free514(int uid,unsigned len){
    if(sceKernelFreeMemBlock(uid)>=0)atomic_fetch_sub(&arena514,aligned514(len));
}
int map_read514(const char *path,unsigned len,uintptr_t *out){
    unsigned bytes=aligned514(len);
    if(!out||!path||!len||len>36u*1024*1024)return -1;
    unsigned reserved=atomic_fetch_add(&arena514,bytes);
    if(reserved+bytes>36u*1024*1024){atomic_fetch_sub(&arena514,bytes);return -1;}
    SceUID block=sceKernelAllocMemBlock("P2Level",SCE_KERNEL_MEMBLOCK_TYPE_USER_RW,bytes,NULL);
    if(block<0){atomic_fetch_sub(&arena514,bytes);runtime_console_line("MEM514 block unavailable, falling back to normal mapping");return -1;}
    unsigned char *ptr=NULL;
    if(sceKernelGetMemBlockBase(block,(void **)&ptr)<0||!ptr){map_free514(block,len);return -1;}
    SceUID fd=sceIoOpen(path,SCE_O_RDONLY,0);
    if(fd<0){map_free514(block,len);return -1;}
    unsigned n=0;
    while(n<len){
        unsigned want=len-n>524288?524288:len-n;
        int got=sceIoRead(fd,ptr+n,want);
        if(got<=0||(unsigned)got>want)break;
        n+=got;
    }
    unsigned char last=0;
    int extra=sceIoRead(fd,&last,1);
    sceIoClose(fd);
    if(n!=len||extra){map_free514(block,len);return -1;}
    *out=(uintptr_t)ptr;
    char msg[196];snprintf(msg,sizeof msg,"MEM514 mapped=%u arena=%u %.116s",n,reserved+bytes,path);
    runtime_console_line(msg);
    return block;
}
// The installation is immutable during play. Scan directory metadata once per
// process. A change to a package, add-on or installed language expires the cache.
static uint32_t hash514(uint32_t h,const void *data,size_t len){
    const unsigned char *p=data;
    while(len--)h=(h^*p++)*16777619u;
    return h;
}
unsigned signature514(const char *root){
    static const char *dirs[]={"Maps","System","Animations","Textures","StaticMeshes","Paradise Lost/Maps","Paradise Lost/System","Paradise Lost/Animations","Paradise Lost/Textures","Paradise Lost/StaticMeshes"};
    unsigned hash=2166136261u;
    for(unsigned i=0;i<sizeof dirs/sizeof *dirs;i++){
        char dir[384];if((unsigned)snprintf(dir,sizeof dir,"%s/%s",root,dirs[i])>=sizeof dir)return 0;
        SceUID fd=sceIoDopen(dir);if(fd<0){if(i<5)return 0;continue;}
        SceIoDirent e;int rc;
        while(1){
            memset(&e,0,sizeof e);rc=sceIoDread(fd,&e);if(rc<=0)break;
            const char *x=strrchr(e.d_name,'.');
            if(!x||(strcasecmp(x,".u")&&strcasecmp(x,".utx")&&strcasecmp(x,".usx")&&strcasecmp(x,".ukx")&&strcasecmp(x,".fuk")&&strcasecmp(x,".int")))continue;
            unsigned h=hash514(i+1,e.d_name,strlen(e.d_name));
            h=hash514(h,&e.d_stat.st_size,sizeof e.d_stat.st_size);
            h=hash514(h,&e.d_stat.st_mtime,sizeof e.d_stat.st_mtime);
            hash+=h;
        }
        sceIoDclose(fd);if(rc<0)return 0;
    }
    return hash;
}

int scene_block600(uintptr_t *base){
    SceKernelFreeMemorySizeInfo mem={.size=sizeof mem};
    if(!base||sceKernelGetFreeMemorySize(&mem)<0)return -1;
    // The packet is dropped after submitting the new level. Leave 12 MiB
    // normal and all contiguous RAM for other application allocations.
    SceUID block=-1;
    if(mem.size_user>=13*1024*1024)
        block=sceKernelAllocMemBlock("P2Scene",SCE_KERNEL_MEMBLOCK_TYPE_USER_RW,1024*1024,NULL);
    if(block<0)return -1;
    void *ptr=NULL;
    if(sceKernelGetMemBlockBase(block,&ptr)<0||!ptr){
        sceKernelFreeMemBlock(block);
        return -1;
    }
    *base=(uintptr_t)ptr;
    return block;
}
void scene_free600(int uid){sceKernelFreeMemBlock(uid);}



// The retail game can spread ignition through several hundred linked actors.
unsigned int sceUserMainThreadStackSize=1024u*1024u;
int vm_room63(unsigned depth){
    uintptr_t sp;
    __asm__ volatile ("mov %0, sp" : "=r"(sp));
    static uintptr_t low,high;
    static unsigned warned;
    if(!low||sp<low||sp>high){
        SceKernelThreadInfo info={.size=sizeof info};
        if(sceKernelGetThreadInfo(sceKernelGetThreadId(),&info)<0)return depth<64;
        low=(uintptr_t)info.stack;high=low+info.stackSize;
    }
    if(sp>=low+65536u&&sp<=high)return 1;
    if(warned++<4){
        char b[96];snprintf(b,sizeof b,"STACK63 stopped deep script branch depth=%u available=%u",depth,(unsigned)(sp-low));
        runtime_console_line(b);
    }
    return 0;
}

int dev_room63(void){
    Heap49 h=sample49();
    return h.room>=13u*MIB49;
}
