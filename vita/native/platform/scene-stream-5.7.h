/* 5.0 consumer, native scene from FUK/USX/UTX. No level cache on the card. */
typedef struct { size_t length; void *owner; } Source500;
extern int direct_open500(const char *,int,const char *,Source500 *);
extern int direct_read53d(const Source500 *,size_t,void *,size_t);
extern void direct_close500(Source500 *);
extern int preload_room49(unsigned);
extern void memory_log49(const char *);
/* Only a confirmed destination starts a job. While it runs the active scene,
 * graphics allocator and live lamps remain owned by the graphics thread. */
extern int direct_prepare61(const char *,const char *,int,Source500 *);
extern void map_lights57(const float *,unsigned,int,int);
static int valid_name500(const char *);
static Source500 scene500, pending61;
static size_t cursor500;
static SceUID job61=-1;
static char level61[49],profile61[384];
static float lights61[1024*7];
static unsigned count61;
static int sky61,yaw61,cold61,pl78;
static uint64_t started61,ended61;
static int read61(SceSize size,void *arg){
    (void)size;(void)arg;
    sceKernelChangeThreadCpuAffinityMask(sceKernelGetThreadId(),SCE_KERNEL_CPU_MASK_SYSTEM);
    int ok=direct_prepare61(profile61,level61,cold61|(pl78<<1),&pending61);
    ended61=sceKernelGetProcessTimeWide();
    return ok;
}
static void reap49(void){} /* the consumer, not the event loop, owns the packet */
static int finish61(const char *requested){
    if(job61<0)return 0;
    uint64_t wait=sceKernelGetProcessTimeWide();
    int status=0;
    if(sceKernelWaitThreadEnd(job61,&status,NULL)<0)return -1;
    sceKernelDeleteThread(job61);job61=-1;
    int use=requested&&status==1&&pending61.owner&&(campaign27==3)==pl78&&
        !strcmp(level61,requested)&&!strcmp(game_path341(),profile61);
    if(use){
        scene500=pending61;pending61=(Source500){0};
        map_lights57(lights61,count61,sky61,yaw61);
    }else if(pending61.owner)direct_close500(&pending61);
    uint64_t done=sceKernelGetProcessTimeWide();
    char line[176];
    snprintf(line,sizeof line,"STREAM61 map=%s used=%d allow_build=%d read_ms=%u overlap_ms=%u wait_ms=%u",
        level61,use,cold61,(unsigned)((ended61-started61)/1000),
        (unsigned)(((ended61<wait?ended61:wait)-started61)/1000),(unsigned)((done-wait)/1000));
    runtime_console_line(line);
    return use;
}
void scene_cancel49(void){(void)finish61(NULL);}
void scene_hint49(const char *map,int confirmed){
    if(!confirmed||!valid_name500(map)||job61>=0)return;
    const char *path=game_path341();
    if(!path||strlen(path)>=sizeof profile61||!preload_room49(48u<<20))return;
    /* The game thread must still have space for package exports and the
       live VM while the decoder is running. On a tight heap only probe
       the validated cache, then fall back to the sequential loader. */
    pl78=campaign27==3;
    cold61=preload_room49((!strcmp(map,"intro")||!strcmp(map,"suburbs-3")?98u:144u)<<20);
    strcpy(profile61,path);strcpy(level61,map);count61=0;sky61=yaw61=0;
    started61=ended61=sceKernelGetProcessTimeWide();
    job61=sceKernelCreateThread("P2SceneRead",read61,0x10000110,1024*1024,0,0,NULL);
    if(job61>=0&&sceKernelStartThread(job61,0,NULL)<0){
        sceKernelDeleteThread(job61);job61=-1;
    }
}




static void close_scene21(void){
    if(scene500.owner)direct_close500(&scene500);
    cursor500=0;
}
static size_t read_scene21(void *out,size_t size,size_t count){
    if(!size||!out||!scene500.owner||cursor500>scene500.length||count>(scene500.length-cursor500)/size)return 0;
    if(!direct_read53d(&scene500,cursor500,out,size*count))return 0;
    cursor500+=size*count;
    return count;
}
static int valid_name500(const char *map){
    if(!map||!*map||strlen(map)>48)return 0;
    for(const unsigned char *p=(const unsigned char*)map;*p;p++){
        if(!((*p>='a'&&*p<='z')||(*p>='A'&&*p<='Z')||(*p>='0'&&*p<='9')||*p=='-'||*p=='_'))return 0;
    }
    return 1;
}
static Source500 *open_scene(const char *map){
    close_scene21();
    if(!valid_name500(map))return NULL;
    int staged=finish61(map);
    if(staged<0)return NULL;
    if(!staged&&!direct_open500(game_path341(),campaign27==3,map,&scene500))return NULL;
    return &scene500;
}
static int valid_edge54(uint32_t tag){
    unsigned kind=tag>>16,side=tag&65535;
    return ((kind==16||kind==66||kind==67)&&side==128)|| (kind==0||kind==1||kind==3||kind==5||kind==8||kind==9||kind==33||kind==64)&&(side==64||side==128||side==256);
}
#include "light-scene-017.h"
static int header(const Source500 *file,uint32_t *h){
    if(file!=&scene500||cursor500||read_scene21(h,1,28)!=28)return 0;
    const int light=!memcmp(h,"PVS8",4);
    const int small=light||!memcmp(h,"PVS7",4);
    if(!small&&memcmp(h,"PVS6",4))return 0;
    if(!h[1]||h[1]>MAX_TRIANGLES||!h[6]||h[6]>MAX_TEXTURES||h[5]>h[1])return 0;
    size_t pos=28+h[1]*64,bytes=0;
    for(unsigned i=0;i<h[6];i++){
        if(pos>file->length||file->length-pos<4)return 0;
        uint32_t edge;if(!direct_read53d(file,pos,&edge,4))return 0;pos+=4;
        if(!valid_edge54(edge))return 0;
        brick_flag0112[i]=(edge>>16)==64;
        mip_kind018[i]=brick_flag0112[i]?0:(uint8_t)(edge>>16);
        unsigned kind=edge>>16,anim=kind==16;edge&=65535;if(!small&&edge==64)return 0;
        tile_size58[i]=kind==67?0:kind==66?16384:2*edge*edge+anim*65536u;
        bytes+=tile_size58[i];pos+=tile_size58[i]+anim*64u+(kind==66?12u:kind==67?16u:0u);
    }
    memset(&light_header017,0,sizeof light_header017);
    if(h[1]*60+bytes>46*1024*1024 || (light?!read_light_header017(file,pos,h[5]):pos!=file->length))return 0;
    texture_bytes=(uint32_t)bytes;
    return 1;
}
int scene_available(const char *map){
    if(!valid_name500(map))return 0;
    for(int dlc=campaign27==3;dlc>=0;dlc--){
        char path[192];
        int n=snprintf(path,sizeof path,"%s/%sMaps/%s.fuk",root500(),dlc?"Paradise Lost/":"",map);
        if(n<0||(size_t)n>=sizeof path)return 0;
        FILE *f=fopen(path,"rb");
        if(!f)continue;
        uint32_t magic=0;
        int valid=fread(&magic,1,4,f)==4&&magic==0x9E2A83C1u;
        fclose(f);return valid;
    }
    return 0;
}
