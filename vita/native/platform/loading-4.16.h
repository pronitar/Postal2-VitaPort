#ifndef POSTAL_LOADING219_H
#define POSTAL_LOADING219_H
/* Day is one-based within the campaign. The imported cards already include
   the localized weekday. Intermission messages and errors stay with line21. */
#ifndef LOADING219_PATH
#define LOADING219_PATH "ux0:data/postal2-vita/loading219.bin"
#endif

#if defined(__vita__) || defined(__psp2__) || defined(__PSP2__)
extern void runtime_checkpoint31(const char *);
#define LOAD_LOG31(label) runtime_checkpoint31(label)
#else
#define LOAD_LOG31(label) ((void)0)
#endif
static vita2d_texture *day_card48;
static void release_day48(void){
    if(!day_card48)return;
    vita2d_wait_rendering_done();
    vita2d_free_texture(day_card48);
    day_card48=NULL;
    LOAD_LOG31("day card released");
}
static int load_card413(const char *path,int campaign,int day,const char *msg){
    static const int days[]={5,2,7,5};
    enum { bytes=512*512*2 };
    if((unsigned)campaign>=4 || day<1 || day>days[campaign])return 0;
    (void)path;
    Stream53c *f=ui500_open(root500(),10,(campaign==1?5:0)+day);
    if(!f)return 0;
    int ok=0;
    vita2d_wait_rendering_done();
    vita2d_texture *tex=vita2d_create_empty_texture_format(512,512,SCE_GXM_TEXTURE_FORMAT_R5G6B5);
    void *p=tex?vita2d_texture_get_datap(tex):NULL;
    ok=p && ui500_read(p,1,bytes,f)==bytes;
    ui500_close(f);
    if(ok){
        extern unsigned p2_gxm_faults60b(void);
        for(unsigned attempt=0;attempt<2;attempt++){
        unsigned faults=p2_gxm_faults60b();
        begin(NULL,960,544,0xff000000);
        if(!p2_active75()){ok=0;continue;}
        ok=1;
        /* Original 4:3 presentation, entire card visible on the Vita. */
        vita2d_draw_texture_scale(tex,117,0,726.f/512,544.f/512);
        if(msg&&*msg){
            solid(117,490,726,40,0xb0000000);
            shell_hint212(499,694,msg);
        }
        finish21(1);
        if(faults==p2_gxm_faults60b()){
            LOAD_LOG31("day card presented");
            break;
        }
        if(!attempt){sceDisplayWaitVblankStart();continue;}
        LOAD_LOG31("day card GXM failed");
        ok=0;
        }

    }
    if(ok){release_day48();day_card48=tex;}
    else if(tex)vita2d_free_texture(tex);
    return ok;
}
static int loading219(int campaign,int day,const char *msg){
    return load_card413(NULL,campaign,day,msg);
}
#ifndef LOADING413_PATH
#define LOADING413_PATH "ux0:data/postal2-vita/loading413.bin"
#endif
static int saved_card413(int campaign,int day){
    return loading219(campaign,day,NULL);
}
#endif
