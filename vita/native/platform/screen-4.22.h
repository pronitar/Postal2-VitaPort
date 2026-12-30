#include "player-fire-4.22.h"
// Two original brush textures and Engine.WhiteSquareTexture in HUD order.
// Allocate once, only when the script actually activates the effect.
static void draw_catnip416(void){
    static vita2d_texture *brush[2];
    static int loaded;
    if(!loaded){
        loaded=1;
        Stream53c *native=ui500_open(root500(),7,0);
        char header[8];
        if(native&&ui500_read(header,1,8,native)==8&&!memcmp(header,"P2NIP416",8)){
            for(int i=0;i<2;i++){
                vita2d_texture *tex=vita2d_create_empty_texture(256,256);
                if(!tex)break;
                if(ui500_read(vita2d_texture_get_datap(tex),4,65536,native)!=65536){vita2d_free_texture(tex);break;}
                vita2d_texture_set_filters(tex,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
                brush[i]=tex;
            }
        }
        if(native)ui500_close(native);
    }
    for(int i=0;i<3;i++){
        const Swirl416 *s=fx30.swirl416+i;
        if(!s->rgba||s->scale<=0.f)continue;
        float x=s->x*960.f,y=s->y*544.f,w=s->scale*960.f,h=s->scale*544.f;
        if(i==2)solid(x,y,w,h,s->rgba);
        else if(brush[i])vita2d_draw_texture_tint_scale(brush[i],x,y,w/256.f,h/256.f,s->rgba);
    }
}
/* Apply changes before HUD. The common pass samples the scene texture once. */
static void background30(int quality){
    float sx=960.f/width22[quality], sy=544.f/height22[quality];
    vita2d_texture *frame=target[quality];
    if(!covered42&&fx30.ceiling>0.f){
        uint32_t l=255u-(unsigned)(25.f*clamp(fx30.ceiling,0.f,1.f));
        vita2d_draw_texture_tint_scale(frame,0,0,sx,sy,0xff000000u|l*0x010101u);
    }else vita2d_draw_texture_scale(frame,0,0,sx,sy);
    if(!fx30.injury&&fx30.nip<=0.f&&!fx30.hot&&!hurt_visible421())return;
    float t=phase30();
    if(fx30.nip>0.f)draw_catnip416();
    if(fx30.injury){
        float w=fx30.injury==2?.72f:1.f;
        float d=1.04f+.026f*w*sinf(5.f*t);
        uint32_t tint=0x00d3a6ff;
        vita2d_draw_texture_tint_scale_rotate(frame,480,272,sx*d,sy*d,.032f*w*sinf(3.2f*t),((uint32_t)(w*108.f)<<24)|tint);
        if(fx30.injury){
            vita2d_draw_texture_tint_scale_rotate(frame,480+16.f*w*sinf(2.4f*t),272+8.f*w*cosf(4.5f*t),sx*1.12f,sy*1.12f,-.065f*w*sinf(3.2f*t),0x54ffbfbd);
        }
    }
    // Keep the body emitter visible in first person. Its lifetime and
    // extinction come exclusively from the live MyBodyFire object.
    if(fx30.hot && !fx30.hide && !panel_open && !vend410.active && sheet421 &&
        torso57.rows && width421 && height421 && vita2d_pool_free_space()>65536u+4096u){
        const unsigned n=torso57.max_particles<6?torso57.max_particles:6;
        float life=fmaxf(.1f,.5f*(torso57.life[0]+torso57.life[1]));
        float tm=phase30()/life;
        vita2d_set_blend_mode_add(1);
        for(unsigned i=0;i<n;i++){
            float t=tm+i*.618034f;t-=floorf(t);
            float x=480.f+(i&1?1.f:-1.f)*(180.f+99.f*(i/2)+23.f*sinf(5.f*t+i));
            float y=572.f-145.f*t,r=46.f+54.f*t;
            unsigned row=(unsigned)(4.f*t)%4;
            unsigned v=(unsigned)(145.f*sinf(3.14159265f*t));
            vita2d_draw_texture_tint_part_scale(sheet421,x-r,y-r,0.f,row*height421*.25f,
                width421,height421*.25f,2.f*r/width421,8.f*r/height421,0xff000000u|v*0x010101u);
        }
        vita2d_set_blend_mode_add(0);
    }
    player_fire420(fx30.hot,fx30.hide,panel_open,vend410.active);
}
#include "title-4.16.h"
static void overlay30(void){
    int intro=!strcasecmp(map_name,"intro");
    if(intro||(fx30.aspect>=1.f&&fx30.aspect<=4.f)){
        int border=intro?54:(int)(272.f-480.f/fx30.aspect);
        if(border>0){solid(0,0,960,border,0xff000000);solid(0,544-border,960,border,0xff000000);}
    }
    if(fx30.fade>0.001f){
        uint32_t color=(uint32_t)(fx30.fade*255.f+.5f)<<24;
        for(int i=0;i<3;i++)if(isfinite(fx30.fog[i]))color|=(uint32_t)(clamp(fx30.fog[i],0.f,1.f)*255.f)<<(8*i);
        solid(0,0,960,544,color);
    }
    draw_title30();
}


