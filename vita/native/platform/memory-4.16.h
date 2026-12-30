#ifndef POSTAL_MEMORY_49_H
#define POSTAL_MEMORY_49_H
#include <stdatomic.h>
#ifndef MEMORY49_TEST
#include <psp2/kernel/sysmem.h>
#endif
#define MIB49 (1024u*1024u)
/* Shipped scenes + world + scenery <= 48 MiB, model vertices 13, weapon 2,
   GXM parameter buffer 16, rings 3, depth/stencil + pool + misc 6, transient/system 8.
   Do not add CDRAM or PHYCONT to the USER pool. */
#define OUTSIDE49 (60u*MIB49)
#define BASE49 (256u*MIB49)
unsigned int _newlib_heap_size_user = BASE49;
static unsigned boot_user49, probes49, peak49;
static atomic_uint optional49;
_Static_assert(ATOMIC_INT_LOCK_FREE==2,"audio needs lock-free pressure flag");
extern void __real__init_vita_heap(void);

/* Called from crt0 before newlib reent/malloc. Kernel calls only.
   Check the same USER_RW block as newlib, which does not retry on failure. */
void __wrap__init_vita_heap(void){
    SceKernelFreeMemorySizeInfo info;
    info.size=sizeof info;
    if(sceKernelGetFreeMemorySize(&info)==0 && info.size_user>0 &&
       (unsigned)info.size_user<=512u*MIB49){
        boot_user49=(unsigned)info.size_user;
        if(boot_user49>BASE49+OUTSIDE49){
            unsigned candidate=(boot_user49-OUTSIDE49)&~(MIB49-1u);
            for(;candidate>BASE49;candidate-=MIB49){
                ++probes49;
                int id=sceKernelAllocMemBlock("p2heap49",SCE_KERNEL_MEMBLOCK_TYPE_USER_RW,candidate,NULL);
                if(id<0)continue;
                if(sceKernelFreeMemBlock(id)==0)_newlib_heap_size_user=candidate;
                break;
            }
        }
    }
    __real__init_vita_heap();
}

typedef struct {unsigned used,arena,room,tail;} Heap49;
/* Only the game thread takes allocator samples. Free holes count towards
   room, but not towards the estimated expandable top chunk. */
static Heap49 sample49(void){
    struct mallinfo m=mallinfo();
    unsigned cap=_newlib_heap_size_user, used=m.uordblks, arena=m.arena;
    unsigned room=used<=cap?cap-used:0;
    unsigned tail=arena<=cap && m.keepcost<=arena ? cap-arena+m.keepcost : 0;
    if(tail>room)tail=room;
    if(used>peak49)peak49=used;
    atomic_store_explicit(&optional49,room>=40u*MIB49 && tail>=4u*MIB49,memory_order_relaxed);
    return (Heap49){used,arena,room,tail};
}
int heap_pressure48(void){
    Heap49 h=sample49();
    return h.room<28u*MIB49 || h.tail<2u*MIB49;
}
int preload_room49(unsigned bytes){
    if(!bytes)return atomic_load_explicit(&optional49,memory_order_relaxed);
    Heap49 h=sample49();
    return bytes<=h.room && h.room-bytes>=40u*MIB49 &&
           bytes<=h.tail && h.tail-bytes>=4u*MIB49;
}
uint32_t clip_budget49(void){
    Heap49 h=sample49();
    /* The tail is not a measure of reusable space inside the arena.
       Drop clips only under real pressure. Loading a new map has its
       own allocation, and save/travel trim separately. */
    if(h.room<8u*MIB49)return 0;
    if(h.room<16u*MIB49)return 12u*MIB49;
    if(h.room<24u*MIB49)return 20u*MIB49;
    return 32u*MIB49;
}
void memory_log49(const char *stage){
    Heap49 h=sample49();
    SceKernelFreeMemorySizeInfo info;
    info.size=sizeof info;
    int ok=sceKernelGetFreeMemorySize(&info)==0;
    lock513();
    if(!runtime_log){
        unlock513();
        return;
    }
    fprintf(runtime_log,"MEM49 %s boot_user=%u reserve=%u probes=%u heap_limit=%u used=%u arena=%u room=%u tail_est=%u sampled_peak=%u user=%d cdram=%d phycont=%d optional=%u\n",
            stage?stage:"?",boot_user49,OUTSIDE49,probes49,_newlib_heap_size_user,
            h.used,h.arena,h.room,h.tail,peak49,ok?info.size_user:-1,
            ok?info.size_cdram:-1,ok?info.size_phycont:-1,(unsigned)preload_room49(0));
    /* Complete the periodic telemetry batch, or flush the phase checkpoint. */
    fflush(runtime_log);
    unlock513();
}
#endif
