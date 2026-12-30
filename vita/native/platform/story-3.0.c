/* Included by scene after the usual pad, menu and rendering helpers. */
#include "story-3.0.h"
#ifndef STORY30_DIR
#define STORY30_DIR "ux0:data/postal2-vita/story30/"
#endif
#define STORY30_SKIP (SCE_CTRL_START|SCE_CTRL_CROSS|SCE_CTRL_CIRCLE)

static int skip30(SceCtrlData *pad){
    unsigned before=pad->buttons;
    if(sceCtrlPeekBufferPositive(0,pad,1)<=0)return 0;
    return (pad->buttons&~before&STORY30_SKIP)!=0;
}

static int play30(FILE *f,SceCtrlData *pad,const char *track){
    if(!open30(f))return 0;
    Roq30 *r=calloc(1,sizeof *r);
    if(!r)return 0;
    int result=0;
    vita2d_texture *image=vita2d_create_empty_texture(512,256);
    if(!image){free(r);return 0;}
    vita2d_texture_set_filters(image,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    uint64_t start=0;
    unsigned audio_ms=0;
    for(;;){
        int ok=frame30(f,r);
        if(ok<0)break;
        if(!ok){
            uint64_t end=start+r->frames*1000000ULL/30;
            if(audio_ms<=240000&&end<start+audio_ms*1000ULL)end=start+audio_ms*1000ULL;
            result=1;
            while(sceKernelGetProcessTimeWide()<end){
                if(skip30(pad)){result=2;break;}
                sceDisplayWaitVblankStart();
            }
            break;
        }
        if(skip30(pad)){result=2;break;}
        if(r->frames==1){
            if(sound_on&&volume27){
                audio_ms=audio_map27(track);
                if(!audio_ms)runtime_console_line("Story audio unavailable");
            }
            start=sceKernelGetProcessTimeWide();
        }
        uint64_t target=start+(r->frames-1)*1000000ULL/30;
        if(sceKernelGetProcessTimeWide()>target+33333)continue;
        memcpy(vita2d_texture_get_datap(image),r->pixels[(r->frames-1)&1],sizeof r->pixels[0]);
        while(sceKernelGetProcessTimeWide()<target)sceDisplayWaitVblankStart();
        begin(NULL,960,544,0xff000000);
        vita2d_draw_texture_part_scale(image,0,32,0,0,512,256,1.875f,1.875f);
        finish21(1);
    }
    vita2d_free_texture(image);
    free(r);
    return result;
}

static int credits30(FILE *f,SceCtrlData *pad){
    enum { ROWS=4352, WINDOW=1024, VIEW=640 };
    uint8_t line[1024];
    if(fread(line,1,8,f)!=8||memcmp(line,"P2CR3000",8))return 0;
    vita2d_texture *image=vita2d_create_empty_texture_format(1024,WINDOW,SCE_GXM_TEXTURE_FORMAT_R5G6B5);
    if(!image)return 0;
    vita2d_texture_set_filters(image,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    uint16_t *pixels=vita2d_texture_get_datap(image);
    memset(pixels,0,1024*WINDOW*2);
    int result=0,loaded=0;
    const uint64_t start=sceKernelGetProcessTimeWide();
    for(;;){
        if(skip30(pad)){result=2;break;}
        uint64_t elapsed=sceKernelGetProcessTimeWide()-start;
        int top=(int)(elapsed*48/1000000ULL)-VIEW;
        if(top>=ROWS){result=loaded==ROWS;break;}
        while(loaded<ROWS&&loaded<top+VIEW+2){
            if(fread(line,1,1024,f)!=1024)goto done;
            uint16_t *dst=pixels+(loaded%WINDOW)*1024;
            for(int i=0;i<1024;i++){
                unsigned v=line[i];
                dst[i]=((v>>3)<<11)|((v>>2)<<5)|(v>>3);
            }
            loaded++;
        }
        begin(NULL,960,544,0xff000000);
        int row=top<0?0:top,limit=top+VIEW<ROWS?top+VIEW:ROWS;
        while(row<limit){
            int src=row%WINDOW,n=limit-row;
            if(n>WINDOW-src)n=WINDOW-src;
            vita2d_draw_texture_part_scale(image,44.8f,(row-top)*.85f,0,src,1024,n,.85f,.85f);
            row+=n;
        }
        finish21(1);
        sceDisplayWaitVblankStart();
    }
done:
    vita2d_free_texture(image);
    return result;
}

/* Return 1 on normal completion, 2 on explicit skip, 0 on media failure.
   The caller always owns the actual travel and final statistics. */
int scene_story30(int kind){
    static const char *files[]={NULL,STORY30_DIR "credits.bin",STORY30_DIR "intro.roq",
        STORY30_DIR "pigeons.roq",STORY30_DIR "outro.roq"};
    static const char *tracks[]={NULL,NULL,"AW_IntroSoundtrack.intro",
        "AW_PigeonsSoundtrack.pigeons","AW_OutroSoundtrack.outro"};
    if(kind<1||kind>4||!ready)return 0;
    SceCtrlData pad={0};
    vita2d_wait_rendering_done();
    sceCtrlPeekBufferPositive(0,&pad,1);
    audio_pause(1);
    int result=0;
    FILE *f=fopen(files[kind],"rb");
    if(f){
        result=kind==1?credits30(f,&pad):play30(f,&pad,tracks[kind]);
        fclose(f);
    }
    audio_map_stop27();
    audio_pause(!sound_on);
    for(int i=0;i<45&&(pad.buttons&STORY30_SKIP);i++){
        sceDisplayWaitVblankStart();
        sceCtrlPeekBufferPositive(0,&pad,1);
    }
    pad28_reset();panel_open=0;button_state21=pad.buttons;
    previous=started=sceKernelGetProcessTimeWide();frames=0;
    char log[128];
    snprintf(log,sizeof log,"Story %d: %s",kind,result==1?"finished":result==2?"skipped":"unavailable or invalid");
    runtime_console_line(log);
    return result;
}
