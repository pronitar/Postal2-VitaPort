#ifndef POSTAL_PLAYER_FIRE_421
#define POSTAL_PLAYER_FIRE_421
/* P2Player.NotifyTakeHit -> ClientHurtBars, P2HUD.Tick -> DrawHurtBars.
   Fire on the pawn is a world emitter. The HUD reacts to individual hits,
   including the fade after extinguishing. The two bars share one UTX. */
static vita2d_texture *hurt_tex421;

static uint32_t hurt_red421;
static float hurt_size421;

int scene_hurt_texture421(const uint8_t *rgba,uint32_t w,uint32_t h){
    if(hurt_tex421)return 1;
    if(!rgba||w!=64||h!=64)return 0;
    vita2d_texture *tex=vita2d_create_empty_texture(w,h);
    if(!tex)return 0;
    void *dst=vita2d_texture_get_datap(tex);
    if(!dst){vita2d_free_texture(tex);return 0;}
    memcpy(dst,rgba,4u*w*h);
    vita2d_texture_set_filters(tex,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    hurt_tex421=tex;
    return 1;
}

static int load_hurt421(void){
    if(hurt_tex421)return 1;
    FILE *f=fopen("ux0:data/postal2-vita/hurt421.bin","rb");
    if(!f)return 0;
    uint32_t h[4];
    if(fread(h,4,4,f)==4&&!memcmp(h,"P2HRT421",8)&&h[2]==64&&h[3]==64){
        uint8_t *pixels=malloc(64u*64*4);
        if(pixels&&fread(pixels,4,4096,f)==4096&&fgetc(f)==EOF&&!ferror(f))
            scene_hurt_texture421(pixels,64,64);
        free(pixels);
    }
    fclose(f);
    return hurt_tex421!=NULL;
}

/* Invoked once on the game thread after UTX uploads. Each cache is optional. */
uint32_t scene_materials_finish422(void){
    uint32_t ready=0;
    if(load_fire_cache422())ready|=1;
    if(load_fluids_cache422())ready|=2;
    if(load_hurt421())ready|=4;
    return ready;
}

/* The four bytes are already faded in UnrealScript order: up/right/down/left. */
void scene_hurt421(uint32_t red,float ratio){
    hurt_red421=red;
    hurt_size421=3.f+8.f*fminf(1.f,fmaxf(0.f,ratio));
}
static int hurt_visible421(void){return hurt_red421!=0;}

static void player_fire420(unsigned hot,unsigned hidden,int panel,int vendor){
    (void)hot;
    if(!hurt_visible421()||hidden||panel||vendor||!hurt_tex421)return;
    if(vita2d_pool_free_space()<65536u+2048u)return;
    /* HUDSetup centers its 16:10 canvas on ultrawide viewports and sizes
       DrawTile using GetFourByThreeResolution(Canvas) / 1024. */
    const float scale=(544.f*4.f/3.f)/1024.f, cw=544.f*1.6f;
    const float x[4]={480.f,480.f+cw*.5f,480.f,480.f-cw*.5f};
    const float y[4]={0.f,272.f,544.f,272.f};
    vita2d_set_blend_mode_add(1);
    for(unsigned i=0;i<4;i++){
        unsigned red=(hurt_red421>>(i*8))&255u;
        if(!red)continue;
        float sx=scale*((i&1)?hurt_size421:50.f);
        float sy=scale*((i&1)?25.f:hurt_size421);
        vita2d_draw_texture_tint_scale(hurt_tex421,x[i]-32.f*sx,y[i]-32.f*sy,
                                      sx,sy,0xff000000u|red);
    }
    vita2d_set_blend_mode_add(0);
}
#endif
