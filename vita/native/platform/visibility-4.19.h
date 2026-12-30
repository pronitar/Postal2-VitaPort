/* A box is rejected only when entirely outside one of the six planes.
 * Merge consecutive visible triangles with the same material, without
 * bridging culled spans or mixing the sorted cutouts into the opaque pass. */
/* The 5100 tunnel has a real panel at x=-14768. Expand the depth
   interval gradually on the street, without extending the actor range. */
static float road_far48(Vec3 eye){
    if(!road_map48)return far_plane;
    float dx=fmaxf(0.f,fabsf(eye.x+8170.f)-2210.f);
    float dy=fmaxf(0.f,fabsf(eye.y+7750.f)-1150.f);
    float dz=fmaxf(0.f,fabsf(eye.z+3700.f)-240.f);
    float w=1.f-fmaxf(dx,fmaxf(dy,4.f*dz))*(1.f/1650.f);
    if(w<=0.f)return far_plane;
    return far_plane+(9000.f-far_plane)*w*w*(3.f-2.f*w);
}
typedef struct { Vec3 n,abs_n; } Plane25;
static inline Plane25 side25(Vec3 f,Vec3 axis,float scale){
    Vec3 n={f.x+scale*axis.x,f.y+scale*axis.y,f.z+scale*axis.z};
    return (Plane25){n,{fabsf(n.x),fabsf(n.y),fabsf(n.z)}};
}
static inline int in_view25(Vec3 d,Vec3 half,const Plane25 planes[5],float z,float level_far){
    float border=dot(planes[0].abs_n,half)+0.125f;
    if(z+border<near_plane||z-border>level_far)return 0;
    for(int j=1;j<5;j++)
        if(dot(d,planes[j].n)+dot(half,planes[j].abs_n)<-0.125f)return 0;
    return 1;
}
// Hospital SW41 slot 10 is exclusively throbbinmeat-sw (366 faces).
// Other oscillators share a slot with non-animated materials. Leave them alone.
// Stretch follows p2-assets UvModifier::Oscillator, with no pivot offset.
static float stretch_u42,stretch_v42;
static unsigned stretch_left42;
static void stretch_begin42(void){
    stretch_left42=0;
    if(!injured41||face_count41!=12310||switch_count41!=338)return;
    const float tau=6.28318530718f;
    float seconds=(sceKernelGetProcessTimeWide()%1000000000ULL)*.000001f;
    stretch_u42=1.f+.30f*sinf((seconds*.004f+.60f*tau)*tau);
    stretch_v42=1.f+.30f*sinf((seconds*.005f+.50f*tau)*tau);
    stretch_left42=366;
}
static const vita2d_texture_vertex *stretch42(unsigned mat,unsigned start,unsigned n){
    const vita2d_texture_vertex *src=face600(start);
    if(!stretch_left42 || mat!=base_tex33+10 || n>stretch_left42)return src;
    unsigned bytes=3*n*sizeof(*src);
    if(vita2d_pool_free_space()<bytes+196640u)return src;
    vita2d_texture_vertex *dst=vita2d_pool_memalign(bytes,16);
    if(!dst)return src;
    for(unsigned i=0;i<3*n;i++){
        dst[i]=src[i];dst[i].u*=stretch_u42;dst[i].v*=stretch_v42;
    }
    stretch_left42-=n;
    return dst;
}
static unsigned outdoor_light415(int page){
    if(daylight48 || page<0)return 0;
    if(page==3||page==4)return 2;
    if(page==5||page==6||page==11||page==27)return 3;
    if(page<=2||page==10||(page>=15&&page<=25)||page==28)return 1;
    return 0;
}
extern void begin_opaque66(void);
extern void opaque_draw66(const vita2d_texture *,const vita2d_texture_vertex *,unsigned,unsigned);
extern void end_opaque66(unsigned *);
static unsigned report66[3];
extern int opaque_pair80(const vita2d_texture *,const vita2d_texture_vertex *,unsigned,unsigned,unsigned,unsigned);
static unsigned merged80;
static inline unsigned shade80(unsigned mat,unsigned packed){
    unsigned shade=packed&255u;
    static const unsigned palette[]={0xffffffffu,0xffe6e3e1u,0xffc7c2bfu,
                                     0xff383c55u,0xff404890u,0xff545affu,0xff9dabbcu,0xff8493a5u,0xff6a7c90u,0xff3d5064u};
    /* ABGR. 5100, intro and the two Monday maps. Keep alpha and draw
       boundaries intact. The original level lightmaps are not in PVS6. */
    static const unsigned daylight_palette48[]={0xffacc5e6u,0xff909db5u,0xff76839bu,
                                               0xff1d2834u,0xff444b8cu,0xff845dffu,
                                               0xff848376u,0xff5d6158u,0xff5b5955u,0xffffffffu};
    // Warm daylight, dusk and overcast for previously untinted outdoor runs.
    // Leave calibrated maps, interior grades and emissive colors untouched.
    static const unsigned tint415[][3]={{0xffffffffu,0xffe6e3e1u,0xffc7c2bfu},
        {0xffd5e5f3u,0xffc5ced8u,0xffaeb3bau},{0xffa9bfdcu,0xff99acc9u,0xff8796adu},
        {0xffd3c7bcu,0xffbeb1a8u,0xffa59992u}};
    const unsigned color=(horizon_bsp412==32054u && mat<1024 && landscape412[mat])?
        0xffafbfd5u:
        daylight48 && horizon_bsp412==76612u && shade>=3 && shade<=5?bunker_tints419[shade-3]:
        daylight48?daylight_palette48[shade]:
        shade<3?tint415[environment415][shade]:palette[shade];
    return local_tint75(tint_lamps57(color,(packed>>8)&65535u),packed>>24);
}
static inline void flush25(unsigned mat,unsigned start,unsigned n,unsigned packed){
    if(n){
        if(terrain65[mat])sceGxmSetCullMode(vita2d_get_context(),SCE_GXM_CULL_CW);
        opaque_draw66(tex[mat],stretch42(mat,start,n),3*n,shade80(mat,packed));
        if(terrain65[mat])sceGxmSetCullMode(vita2d_get_context(),SCE_GXM_CULL_NONE);
        draws25++;faces25+=n;
    }
}
/* Only static batch visibility can be reused. Material switches, lighting,
   leaf order, animation, NPCs and HUD are still submitted on every frame.
   The exact projection includes the scope and all intermediate zoom levels. */
typedef struct {Vec3 eye,f,r,u;float a,far_z;unsigned generation,groups;} View414;
static View414 previous_view414;
static uint16_t visible414[MAX_BATCHES];
static unsigned listed414;
/* Each job owns a frozen copy of map bounds. No render, VM or GPU pointers
   are touched by the worker. A stale or late job costs no main-thread wait. */
#include <psp2/kernel/cpu.h>
static struct {
    Bounds45 batch[MAX_BATCHES], block[(MAX_BATCHES+BLOCK45-1)/BLOCK45];
    View414 view;
    uint16_t ids[MAX_BATCHES];
    unsigned n,serial,state;
    int request,thread;
    unsigned submitted,used,late,skipped;
} cull80;
static unsigned gather80(const View414 *v,uint16_t *out){
    Plane25 p[5]={side25(v->f,v->r,0),side25(v->f,v->r,-1),side25(v->f,v->r,1),side25(v->f,v->u,-v->a),side25(v->f,v->u,v->a)};
    unsigned n=0;
    for(unsigned base=0;base<v->groups;base+=BLOCK45){
        Bounds45 b=cull80.block[base/BLOCK45];
        Vec3 d=subtract(b.mid,v->eye);
        if(!in_view25(d,b.half,p,dot(d,v->f),v->far_z))continue;
        unsigned limit=base+BLOCK45<v->groups?base+BLOCK45:v->groups;
        for(unsigned j=base;j<limit;j++){
            b=cull80.batch[j];d=subtract(b.mid,v->eye);
            if(in_view25(d,b.half,p,dot(d,v->f),v->far_z))out[n++]=(uint16_t)j;
        }
    }
    return n;
}
static unsigned cull80_stop91;
static int cull_thread80(SceSize size,void *arg){
    (void)size;(void)arg;
    for(;;){
        if(sceKernelWaitSema(cull80.request,1,NULL)<0)break;
        if(__atomic_load_n(&cull80_stop91,__ATOMIC_ACQUIRE))break;
        if(__atomic_load_n(&cull80.state,__ATOMIC_ACQUIRE)!=1)continue;
        cull80.n=gather80(&cull80.view,cull80.ids);
        __atomic_store_n(&cull80.state,2,__ATOMIC_RELEASE);
    }
    return 0;
}
static int init80(void){
    if(cull80.thread!=0)return cull80.thread>=0;
    cull80.thread=-2;
    int sem=sceKernelCreateSema("P2CullJob80",0,0,1,NULL);
    if(sem<0)return 0;
    cull80.request=sem;
    int tid=sceKernelCreateThread("P2Visibility80",cull_thread80,0x10000110,64*1024,0,
           SCE_KERNEL_CPU_MASK_USER_1|SCE_KERNEL_CPU_MASK_USER_2,NULL);
    if(tid<0||sceKernelStartThread(tid,0,NULL)<0){
        if(tid>=0)sceKernelDeleteThread(tid);
        sceKernelDeleteSema(sem);cull80.request=-1;
        runtime_console_line("CULL80 serial");return 0;
    }
    cull80.thread=tid;runtime_console_line("CULL80 worker ready");return 1;
}
static void queue80(View414 view){
    if(ng<256||!generation414||!memcmp(&view,&previous_view414,sizeof view))return;
    if(__atomic_load_n(&cull80.state,__ATOMIC_ACQUIRE)==1){cull80.skipped++;return;}
    if(!init80())return;
    if(cull80.serial!=generation414){
        for(unsigned i=0;i<ng;i++)cull80.batch[i]=(Bounds45){groups[i].mid,groups[i].half};
        memcpy(cull80.block,bounds45,((ng+BLOCK45-1)/BLOCK45)*sizeof(Bounds45));
        cull80.serial=generation414;
    }
    cull80.view=view;
    __atomic_store_n(&cull80.state,1,__ATOMIC_RELEASE);
    if(sceKernelSignalSema(cull80.request,1)<0){__atomic_store_n(&cull80.state,0,__ATOMIC_RELEASE);return;}
    ++cull80.submitted;
}
static int ready80(const View414 *v){
    if(__atomic_load_n(&cull80.state,__ATOMIC_ACQUIRE)!=2||memcmp(&cull80.view,v,sizeof *v)){
        ++cull80.late;return 0;
    }
    ++cull80.used;
    return 1;
}


#include "shop-4.16.h"
static unsigned draw_level25(Vec3 eye,Vec3 f,Vec3 right,Vec3 up,float a,float level_far){
    stretch_begin42();begin_opaque66();
    const View414 view={eye,f,right,up,a,level_far,generation414,ng};
    const int reuse=!memcmp(&view,&previous_view414,sizeof view);
    const Shop416 shop=shop_view416(eye,!reuse && road_map48 && !leaf_mask24[14] && !leaf_mask24[37] && !leaf_mask24[52]);
    if(!reuse){previous_view414=view;listed414=0;}
    const Plane25 planes[5]={side25(f,right,0),side25(f,right,-1),side25(f,right,1),side25(f,up,-a),side25(f,up,a)};
    const int road=road_map48 && level_far>8500.f;
    unsigned count=0,start=0,mat=0,span=0,shade=0;
    const int prepared80=!reuse&&ready80(&view);
    const unsigned limit=reuse?listed414:prepared80?cull80.n:ng;
    for(unsigned k=0;k<limit;k++){
        unsigned i=reuse?visible414[k]:prepared80?cull80.ids[k]:k;
        if(!reuse && !prepared80 && i%BLOCK45==0){
            Bounds45 box=bounds45[i/BLOCK45];
            Vec3 delta=subtract(box.mid,eye);
            if(!in_view25(delta,box.half,planes,dot(delta,f),level_far)){
                k+=BLOCK45-1;
                continue;
            }
        }
        const Batch *b=groups+i;
        /* Suburbs-1 PVS6: the original dark overlay was flattened to
           opaque RGB565. Only omit its 84 faces when replacement labels
           are present. The sign face, rear metal and posts stay intact. */
        if(!reuse && b->mat==413 && road_map48 && panels33==324 && base_tex33==544 &&
           b->first>=281806 && b->first+b->n<=281890)continue;
        float z=0;
        if(!reuse){
        Vec3 d=subtract(b->mid,eye);
        z=dot(d,f);
        /* Base PVS6 walls and the existing tunnel view. Do not extend
           foliage, local props, NPCs, switches or the transparent pass. */
        float reach=level_far;
        if(horizon_bsp412 && z>far_plane){
            if(leaf_mask24[b->mat] || b->first>=horizon_bsp412)reach=far_plane;
            else if(!landscape412[b->mat])reach=fminf(level_far,7200.f);
        }
        if(road && z>far_plane){
            /* Only materials visible down the street in the 5100 comparison.
               Extending all BSP groups here added 12,738 faces in one view. */
            switch(b->mat){
                case 1: case 10: case 34: case 40: case 74: case 93:
                case 155: case 220: case 246: case 369: reach=level_far; break;
                default: reach=fminf(reach,8500.f); break;
            }
        }
        if((!prepared80||reach!=level_far)&&!in_view25(d,b->half,planes,z,reach))continue;
        if(shop.active && hidden416(&shop,b,d))continue;
        visible414[listed414++]=(uint16_t)i;
        }
        if(leaf_mask24[b->mat]){
            if(reuse)z=dot(subtract(b->mid,eye),f);
            leaf_batches24[count++]=(LeafBatch24){z,i};
            draws25++;faces25+=b->n;
            continue;
        }
        unsigned lit=shade42[i]|((illum57[i]&65535u)<<8);
        if(count75)lit|=irradiance75(b)<<24;
        if(!span || shade!=lit || mat!=b->mat || start+span!=b->first || span+b->n>1365 || (nslab600>1 && (start>>FACE_SHIFT600)!=(b->first>>FACE_SHIFT600))){
            if(span && shade==lit && mat==b->mat && !terrain65[mat] && !stretch_left42
                && b->first>start+span && span+b->n<=256 && b->first-start+b->n<21845
                && (nslab600<=1||(start>>FACE_SHIFT600)==((b->first+b->n-1)>>FACE_SHIFT600))
                && opaque_pair80(tex[mat],face600(start),3*span,3*(b->first-start),3*b->n,shade80(mat,shade))){
                draws25++;faces25+=span+b->n;++merged80;span=0;continue;
            }
            flush25(mat,start,span,shade);shade=lit;start=b->first;mat=b->mat;span=0;
        }
        span+=b->n;
    }
    flush25(mat,start,span,shade);
    end_opaque66(report66);
    return count;
}

