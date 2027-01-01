/* One CPU-only bake at a time. The owner and scratch survive until the job
 * has ended. Only the render thread touches descriptors and GPU memory. */
#include <stdatomic.h>

enum { TERRAIN_SLOTS0112 = 4, TERRAIN_SIDE0112 = 256,
       TERRAIN_BYTES0112 = 2*TERRAIN_SIDE0112*TERRAIN_SIDE0112,
       TERRAIN_NONE0112 = MAX_TEXTURES };
_Static_assert(MAX_TEXTURES == 1024, "terrain cache uses 1024 entries");

extern void *terrain_take0112(void *packet, uint8_t *available);
extern int terrain_bake0112(void *owner, unsigned id, uint16_t *pixels);
extern void terrain_close0112(void *owner);

typedef struct { Vec3 low, high; } TerrainBounds0112;
static TerrainBounds0112 terrain_bounds0112[MAX_TEXTURES];
static uint8_t terrain_has0112[MAX_TEXTURES], terrain_shown0112[MAX_TEXTURES];
static unsigned terrain_ids0112[MAX_TEXTURES], terrain_count0112;
static vita2d_texture terrain_atlas0112[TERRAIN_SLOTS0112];
static unsigned terrain_resident0112[TERRAIN_SLOTS0112], terrain_wanted0112[TERRAIN_SLOTS0112];
static uint16_t *terrain_gpu0112;
static SceUID terrain_block0112=-1, terrain_job0112=-1;
static void *terrain_owner0112;
static unsigned terrain_pending0112;
static uint16_t terrain_pixels0112[TERRAIN_BYTES0112/2];
static atomic_int terrain_done0112;
static uint64_t terrain_tick0112;
#if P2_DEV29
static unsigned terrain_loaded0112, terrain_failed0112, terrain_dropped0112;
static uint64_t terrain_report_at0112;
#endif

static int terrain_worker0112(SceSize size, void *arg){
    (void)size;(void)arg;
    int baked=terrain_bake0112(terrain_owner0112,terrain_pending0112,terrain_pixels0112);
    atomic_store_explicit(&terrain_done0112,baked?1:-1,memory_order_release);
    return 0;
}

static void terrain_report0112(const char *event){
#if P2_DEV29
    char line[150];
    snprintf(line,sizeof line,
        "TERRAIN0112 %s candidates=%u uploaded=%u dropped=%u read_failed=%u gpu_KiB=%u",
        event,terrain_count0112,terrain_loaded0112,terrain_dropped0112,
        terrain_failed0112,terrain_block0112>=0?TERRAIN_SLOTS0112*TERRAIN_BYTES0112/1024:0);
    runtime_console_line(line);
#else
    (void)event;
#endif
}

/* The caller has already fenced GXM. A job never reads scene/group memory. */
static void terrain_release0112(void){
    if(terrain_owner0112)terrain_report0112("release");
    if(terrain_block0112>=0)gpu_free(terrain_block0112);
    terrain_block0112=-1;terrain_gpu0112=NULL;terrain_count0112=0;
    memset(terrain_shown0112,0,sizeof terrain_shown0112);
    if(terrain_job0112>=0){
        if(sceKernelWaitThreadEnd(terrain_job0112,NULL,NULL)<0)return;
        sceKernelDeleteThread(terrain_job0112);terrain_job0112=-1;
    }
    terrain_close0112(terrain_owner0112);terrain_owner0112=NULL;
}

static void terrain_open_scene0112(Source500 *file,unsigned nt,unsigned used){
    if(terrain_owner0112 || used>46u*1024u*1024u-TERRAIN_SLOTS0112*TERRAIN_BYTES0112)return;
    terrain_owner0112=terrain_take0112(file->owner,terrain_has0112);
    if(!terrain_owner0112)return;
    for(unsigned i=0;i<nt;i++){
        terrain_has0112[i]=terrain_has0112[i] && terrain65[i] && mip_kind018[i]==0 && leaf_side24[i]<256;
        terrain_bounds0112[i]=(TerrainBounds0112){{INFINITY,INFINITY,INFINITY},{-INFINITY,-INFINITY,-INFINITY}};
    }
    for(unsigned i=0;i<ng;i++){
        const Batch *b=groups+i;
        unsigned mat=b->mat;
        if(mat>=nt || !terrain_has0112[mat])continue;
        TerrainBounds0112 *a=terrain_bounds0112+mat;
        a->low=(Vec3){fminf(a->low.x,b->mid.x-b->half.x),fminf(a->low.y,b->mid.y-b->half.y),fminf(a->low.z,b->mid.z-b->half.z)};
        a->high=(Vec3){fmaxf(a->high.x,b->mid.x+b->half.x),fmaxf(a->high.y,b->mid.y+b->half.y),fmaxf(a->high.z,b->mid.z+b->half.z)};
    }
    for(unsigned i=0;i<nt;i++){
        if(terrain_has0112[i] && isfinite(terrain_bounds0112[i].low.x))terrain_ids0112[terrain_count0112++]=i;
    }
    if(!terrain_count0112){terrain_release0112();return;}
    unsigned bytes=TERRAIN_SLOTS0112*TERRAIN_BYTES0112;
    SceUID block=sceKernelAllocMemBlock("P2TerrainGPU",SCE_KERNEL_MEMBLOCK_TYPE_USER_CDRAM_RW,bytes,NULL);
    void *base=NULL;
    if(block<0 || sceKernelGetMemBlockBase(block,&base)<0 || !base ||
        sceGxmMapMemory(base,bytes,SCE_GXM_MEMORY_ATTRIB_READ)<0){
        if(block>=0)sceKernelFreeMemBlock(block);
        terrain_release0112();return;
    }
    terrain_block0112=block;terrain_gpu0112=base;
    for(unsigned i=0;i<TERRAIN_SLOTS0112;i++){
        vita2d_texture *texture=terrain_atlas0112+i;
        if(sceGxmTextureInitLinear(&texture->gxm_tex,terrain_gpu0112+i*TERRAIN_BYTES0112/2,
            SCE_GXM_TEXTURE_FORMAT_R5G6B5,TERRAIN_SIDE0112,TERRAIN_SIDE0112,0)<0){
            terrain_release0112();return;
        }
        vita2d_texture_set_filters(texture,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&texture->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&texture->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        terrain_resident0112[i]=terrain_wanted0112[i]=TERRAIN_NONE0112;
    }
    terrain_tick0112=0;
#if P2_DEV29
    terrain_loaded0112=terrain_failed0112=terrain_dropped0112=0;
    terrain_report_at0112=0;
#endif
    terrain_report0112("ready");
}

static vita2d_texture *terrain_texture0112(unsigned mat){
    unsigned slot=terrain_shown0112[mat];
    return slot?terrain_atlas0112+slot-1:tex[mat];
}

static int terrain_wants0112(unsigned key){
    if(key==TERRAIN_NONE0112)return 0;
    for(unsigned i=0;i<TERRAIN_SLOTS0112;i++)if(terrain_wanted0112[i]==key)return 1;
    return 0;
}

static void terrain_select0112(Vec3 eye,float yaw){
    float best[TERRAIN_SLOTS0112];
    float fx=cosf(yaw),fy=sinf(yaw);
    for(unsigned i=0;i<TERRAIN_SLOTS0112;i++){
        terrain_wanted0112[i]=TERRAIN_NONE0112;
        best[i]=2304.f*2304.f;
    }
    for(unsigned j=0;j<terrain_count0112;j++){
        unsigned id=terrain_ids0112[j];
        if(!terrain_has0112[id])continue;
        const TerrainBounds0112 *b=terrain_bounds0112+id;
        float x=fmaxf(b->low.x-eye.x,fminf(0.f,b->high.x-eye.x));
        float y=fmaxf(b->low.y-eye.y,fminf(0.f,b->high.y-eye.y));
        float z=fmaxf(b->low.z-eye.z,fminf(0.f,b->high.z-eye.z));
        float penalty=fmaxf(0.f,-(x*fx+y*fy));
        float score=x*x+y*y+4.f*z*z+2.f*penalty*penalty;
        if(terrain_shown0112[id])score*=.82f;
        for(unsigned i=0;i<TERRAIN_SLOTS0112;i++){
            if(score>=best[i])continue;
            for(unsigned k=TERRAIN_SLOTS0112-1;k>i;k--){
                best[k]=best[k-1];terrain_wanted0112[k]=terrain_wanted0112[k-1];
            }
            best[i]=score;terrain_wanted0112[i]=id;
            break;
        }
    }
    memset(terrain_shown0112,0,sizeof terrain_shown0112);
    for(unsigned i=0;i<TERRAIN_SLOTS0112;i++){
        unsigned id=terrain_resident0112[i];
        if(terrain_wants0112(id))terrain_shown0112[id]=i+1;
    }
}

static void terrain_frame0112(Vec3 eye,float yaw,uint64_t now){
    if(!terrain_gpu0112)return;
    int refresh=now>=terrain_tick0112;
    if(refresh){
        terrain_tick0112=now+120000;
        terrain_select0112(eye,yaw);
    }
    if(terrain_job0112>=0){
        int status=atomic_load_explicit(&terrain_done0112,memory_order_acquire);
        if(!status)return;
        unsigned wait=0;
        if(sceKernelWaitThreadEnd(terrain_job0112,NULL,&wait)<0)return;
        sceKernelDeleteThread(terrain_job0112);terrain_job0112=-1;
        if(status<0){
            terrain_has0112[terrain_pending0112]=0;
#if P2_DEV29
            terrain_failed0112++;
#endif
        }else if(terrain_wants0112(terrain_pending0112)){
            for(unsigned i=0;i<TERRAIN_SLOTS0112;i++){
                if(terrain_wants0112(terrain_resident0112[i]))continue;
                memcpy(terrain_gpu0112+i*TERRAIN_BYTES0112/2,terrain_pixels0112,TERRAIN_BYTES0112);
                terrain_resident0112[i]=terrain_pending0112;
                terrain_shown0112[terrain_pending0112]=i+1;
#if P2_DEV29
                terrain_loaded0112++;
#endif
                break;
            }
        }
#if P2_DEV29
        else terrain_dropped0112++;
        if(now>=terrain_report_at0112 || (status>0 && terrain_loaded0112==TERRAIN_SLOTS0112)){
            terrain_report_at0112=now+3000000;
            terrain_report0112("stream");
        }
#endif
    }
    if(!refresh)return;
    for(unsigned i=0;i<TERRAIN_SLOTS0112;i++){
        unsigned id=terrain_wanted0112[i];
        if(id==TERRAIN_NONE0112 || !terrain_has0112[id] || terrain_shown0112[id])continue;
        terrain_pending0112=id;
        atomic_store_explicit(&terrain_done0112,0,memory_order_relaxed);
        /* As in P2SceneRead, inherit the app's allowed cores. The system-only
         * affinity mask rejects user threads on both the SDK and Vita3K. */
        terrain_job0112=sceKernelCreateThread("P2TerrainRead",terrain_worker0112,0x10000110,192*1024,0,0,NULL);
        int start=terrain_job0112<0?terrain_job0112:sceKernelStartThread(terrain_job0112,0,NULL);
        if(start<0){
            if(terrain_job0112>=0)sceKernelDeleteThread(terrain_job0112);
            terrain_job0112=-1;
            terrain_tick0112=now+2000000;
#if P2_DEV29
            char error[96];
            snprintf(error,sizeof error,"TERRAIN0112 worker failed %08x, keeping base", (unsigned)start);
            runtime_console_line(error);
#endif
        }
        break;
    }
}
