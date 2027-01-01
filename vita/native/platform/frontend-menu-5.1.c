typedef struct {
 Vec3 p;float count,rows,fadein,fadeout,life,radius,size0,size1,spin,spin0,vz0,vz1,radial0,radial1;
 float from[3],to[3],scale0,scale1,blend;
} Smoke518;
_Static_assert(sizeof(Smoke518)==104,"Startup sprite ABI");
// Each loaded map has one owner. Park inactive scenes until the game starts.
typedef struct { Vec3 p;float count,rows,fadein,fadeout,dx,dy,small,large,vz; } Fire513;
_Static_assert(sizeof(Fire513)==48,"Emitter ABI");
typedef struct { Vec3 p[4],look[2]; float duration,delay,ease; } Rail512;
typedef struct { float at,length,kind,size,in,out; } Overlay512;
typedef struct { unsigned first,count; vita2d_texture *image; } Draw512;
typedef struct {
    unsigned magic,rails,effects,images,draws,vertices;
    float loop,end;
} Head512;
typedef struct {
    Head512 h;char labels[5][64],ru513[5][64];
    Rail512 rail[64];
    Overlay512 fx[64];
    vita2d_texture *pic[5];
    unsigned fire_count;Fire513 fire[16];Smoke518 smoke;int flame_room;
    Draw512 batch[256];
    vita2d_texture_vertex *v;
    vita2d_color_vertex *shadow75;
    float clipFar75;
    Fog75 distance75;
    uint16_t *idx;
    SceUID memory;
    uint64_t start;
    int state,opening;
} Intro512;
_Static_assert(sizeof(Rail512)==84 && sizeof(Overlay512)==24 && sizeof(Head512)==32 && sizeof(vita2d_texture_vertex)==20,"Matinee stream ABI");
static Intro512 fe22;
static int theme414,theme_error414,wide_glow28;
static Intro512 parked513[3];
static void release_active513(void){
    if(fe22.v)gpu_free(fe22.memory);
    for(unsigned i=0;i<256;i++)if(fe22.batch[i].image)vita2d_free_texture(fe22.batch[i].image);
    for(unsigned i=0;i<5;i++)if(fe22.pic[i])vita2d_free_texture(fe22.pic[i]);
    memset(&fe22,0,sizeof fe22);
}
static void front_free22(void){
    vita2d_wait_rendering_done();
    release_active513();
    for(int i=0;i<3;i++){
        fe22=parked513[i];memset(parked513+i,0,sizeof fe22);
        release_active513();
    }
}
static int stream_tex53c(Stream53c *s,vita2d_texture **out,unsigned w,unsigned h){
    if(!w||!h||w>2048||h>2048||w%8)return 0;
    *out=vita2d_create_empty_texture(w,h);
    if(!*out)return 0;
    vita2d_texture_set_filters(*out,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    return ui500_read(vita2d_texture_get_datap(*out),4,w*h,s)==w*h;
}
#define THEME_PREF414 "ux0:data/POSTAL2Complete/menuchoice414"
extern void audio_theme414(int theme);
static int read_theme414(const char *file){
    FILE *f=fopen(file,"rb");
    if(!f)return -1;
    unsigned char b[8];
    int ok=fread(b,1,8,f)==8&&!memcmp(b,"MENU41",6)&&b[6]<3&&b[7]==255-b[6]&&fgetc(f)==EOF&&!ferror(f);
    fclose(f);
    return ok?b[6]:-1;
}
static int store_theme414(void){
    unsigned char b[8]={'M','E','N','U','4','1',theme414,255-theme414};
    FILE *f=fopen(THEME_PREF414 ".tmp","wb");
    if(!f)return 0;
    int ok=fwrite(b,1,8,f)==8;
    if(fclose(f)||!ok)return 0;
    if(read_theme414(THEME_PREF414 ".bin")>=0){
        remove(THEME_PREF414 ".bak");
        if(rename(THEME_PREF414 ".bin",THEME_PREF414 ".bak"))return 0;
    }else remove(THEME_PREF414 ".bin");
    if(!rename(THEME_PREF414 ".tmp",THEME_PREF414 ".bin"))return 1;
    rename(THEME_PREF414 ".bak",THEME_PREF414 ".bin");
    return 0;
}
static int can_theme52(int id){
    return id==0 || (id==1 && boot_available51(1)) || (id==2 && boot_available51(3));
}
#define LINEAR512 12288
static int front_load22(Stream53c *s,int id){
    Head512 *h=&fe22.h;
    if(ui500_read(h,sizeof *h,1,s)!=1||h->magic!=0x512ace||!h->rails||h->rails>64||
       h->effects>64||h->images<(id==1?3u:4u)||h->images>(id==1?4u:5u)||!h->draws||h->draws>256||!h->vertices||
       h->vertices>600000||!(h->loop>0&&h->end>h->loop))return 0;
    if(ui500_read(fe22.labels,64,5,s)!=5||ui500_read(fe22.ru513,64,5,s)!=5)return 0;
    if(ui500_read(&fe22.distance75,12,1,s)!=1)return 0;
    if(ui500_read(fe22.rail,sizeof(Rail512),h->rails,s)!=h->rails||
       ui500_read(fe22.fx,sizeof(Overlay512),h->effects,s)!=h->effects)return 0;
    for(unsigned i=0;i<h->images;i++){
        unsigned wh[2];
        if(ui500_read(wh,4,2,s)!=2||!stream_tex53c(s,&fe22.pic[i],wh[0],wh[1]))return 0;
    }
    if(id==0&&h->images==5&&ui500_read(&fe22.smoke,sizeof(Smoke518),1,s)!=1)return 0;
    if(ui500_read(&fe22.fire_count,4,1,s)!=1||fe22.fire_count>16)return 0;
    if(fe22.fire_count&&ui500_read(fe22.fire,sizeof(Fire513),fe22.fire_count,s)!=fe22.fire_count)return 0;
    unsigned bytes=h->vertices*sizeof(*fe22.v);
    unsigned lighting75=id==1?h->vertices*sizeof(vita2d_color_vertex):0;
    fe22.v=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_CDRAM_RW,bytes+LINEAR512*2+lighting75,4,SCE_GXM_MEMORY_ATTRIB_READ,&fe22.memory);
    if(!fe22.v)return 0;
    fe22.idx=(uint16_t *)((uint8_t*)fe22.v+bytes);
    fe22.shadow75=lighting75?(vita2d_color_vertex *)(fe22.idx+LINEAR512):NULL;
    for(unsigned i=0;i<LINEAR512;i++)fe22.idx[i]=i;
    unsigned first=0;
    for(unsigned i=0;i<h->draws;i++){
        Draw512 *b=&fe22.batch[i];b->first=first;
        if(ui500_read(&b->count,4,1,s)!=1)return 0;
        int room=(b->count>>31)!=0;
        b->count&=0x7fffffffu;
        if(!b->count||b->count%3||b->count>h->vertices-first)return 0;
        if(room){
            if(id!=0||!fe22.pic[3])return 0;
            fe22.flame_room=1;
        }else if(!stream_tex53c(s,&b->image,128,128))return 0;
        if(ui500_read(fe22.v+first,sizeof(*fe22.v),b->count,s)!=b->count)return 0;
        if(fe22.shadow75){
            uint8_t alpha[1024];
            for(unsigned k=0;k<b->count;){
                unsigned n=b->count-k;if(n>sizeof alpha)n=sizeof alpha;
                if(ui500_read(alpha,1,n,s)!=n)return 0;
                for(unsigned j=0;j<n;j++){
                    unsigned i=first+k+j;
                    vita2d_texture_vertex p=fe22.v[i];
                    fe22.shadow75[i]=(vita2d_color_vertex){p.x,p.y,p.z,(unsigned)alpha[j]<<24};
                }
                k+=n;
            }
        }
        vita2d_texture *image=room?fe22.pic[3]:b->image;
        sceGxmTextureSetUAddrMode(&image->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&image->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        first+=b->count;
    }
    if(first!=h->vertices)return 0;
    float eye2=0.f,scene2=0.f;
    for(unsigned i=0;i<h->rails;i++)for(unsigned j=0;j<4;j++){
        Vec3 e=fe22.rail[i].p[j];
        eye2=fmaxf(eye2,dot(e,e));
    }
    for(unsigned i=0;i<first;i++){
        const vita2d_texture_vertex *p=fe22.v+i;
        float d=p->x*p->x+p->y*p->y+p->z*p->z;
        if(!isfinite(d))return 0;
        if(d>scene2)scene2=d;
    }
    // Include a guard for depth quantisation (LESS), even at a corner.
    fe22.clipFar75=fmaxf(16000.f,1.02f*(sqrtf(eye2)+sqrtf(scene2)));
    if(!isfinite(fe22.clipFar75))return 0;
    char range[80];snprintf(range,sizeof range,"ROOM75 theme=%d far=%.0f",id,(double)fe22.clipFar75);
    runtime_console_line(range);
    return 1;
}
static int load_theme414(int id){
    if(!can_theme52(id))return 0;
    if(fe22.state==1&&theme414==id)return 1;
    vita2d_wait_rendering_done();
    int old=fe22.state==1?theme414:-1;
    if(old>=0){parked513[old]=fe22;memset(&fe22,0,sizeof fe22);}
    if(parked513[id].state==1){
        fe22=parked513[id];memset(parked513+id,0,sizeof fe22);
        theme414=id;fe22.start=0;fe22.opening=0;
        runtime_console_line("CACHE513 startup map hit");return 1;
    }
    uint64_t t=sceKernelGetProcessTimeWide();
    Stream53c *s=ui500_open(root500(),8,id);
    int ok=s&&front_load22(s,id);
    if(s)ui500_close(s);
    char msg[150];
    snprintf(msg,sizeof msg,"SCENE512 theme=%d ready=%d ms=%u steps=%u triangles=%u draws=%u intro_ms=%u",id,ok,
        (unsigned)((sceKernelGetProcessTimeWide()-t)/1000),fe22.h.rails,fe22.h.vertices/3,fe22.h.draws,(unsigned)(fe22.h.loop*1000));
    runtime_console_line(msg);
    if(!ok){
        release_active513();
        if(old>=0){fe22=parked513[old];memset(parked513+old,0,sizeof fe22);theme414=old;}
        else fe22.state=-1;
        return 0;
    }
    theme414=id;fe22.state=1;return 1;
}
static void restore_theme414(void){
    int id=read_theme414(THEME_PREF414 ".bin");
    if(id<0)id=read_theme414(THEME_PREF414 ".bak");
    if(!can_theme52(id))id=0;
    theme_error414=!load_theme414(id);
    if(theme_error414&&id)load_theme414(0);
}
static void preload_menu514(void){
    uint64_t start=sceKernelGetProcessTimeWide();
    restore_theme414();
    int selected=theme414;
    for(int id=0;id<3;id++){
        if(id==selected||!can_theme52(id))continue;
        if(!load_theme414(id))runtime_console_line("MENU514 optional scene unavailable");
    }
    if(!load_theme414(selected))theme_error414=1;
    fe22.start=0;
    char line[128];
    snprintf(line,sizeof line,"MENU514 selected=%d resident=%d ms=%u",theme414,
      (fe22.state==1)+(parked513[0].state==1)+(parked513[1].state==1)+(parked513[2].state==1),
      (unsigned)((sceKernelGetProcessTimeWide()-start)/1000));
    runtime_console_line(line);
}
static void change_theme414(int delta){
    int old=theme414;
    for(int i=1;i<=2;i++){
        int id=(old+3+i*delta)%3;
        if(!load_theme414(id))continue;
        theme_error414=store_theme414()?0:2;
        return;
    }
    load_theme414(old);theme_error414=1;
}
static void menu_assets49(void){
    if(!fe22.state)restore_theme414();
}
static Vec3 unit22(Vec3 a){
    float d=1.f/sqrtf(fmaxf(.001f,dot(a,a)));
    return (Vec3){a.x*d,a.y*d,a.z*d};
}
static Vec3 lerp512(Vec3 a,Vec3 b,float t){
    return (Vec3){a.x+(b.x-a.x)*t,a.y+(b.y-a.y)*t,a.z+(b.z-a.z)*t};
}
static void camera512(float time,Vec3 *eye,Vec3 *look){
    Rail512 *k=fe22.rail;
    for(unsigned i=1;i<fe22.h.rails&&time>=k->duration;i++){time-=k->duration;k++;}
    float t=clamp(time/k->duration,0,1);
    Vec3 a=lerp512(k->p[0],k->p[1],t),b=lerp512(k->p[1],k->p[2],t),c=lerp512(k->p[2],k->p[3],t);
    *eye=lerp512(lerp512(a,b,t),lerp512(b,c,t),t);
    float s=k->ease>0?clamp((time-k->delay)/k->ease,0,1):t;
    *look=lerp512(k->look[0],k->look[1],s);
}
static float noise513(unsigned seed){
    seed^=seed>>16;seed*=0x7feb352du;seed^=seed>>15;seed*=0x846ca68bu;seed^=seed>>16;
    return (seed&65535u)/65535.f;
}
// The startup scene keeps its Matinee projection and depth buffer. One batch
// of camera-facing quads samples the imported UE2 vertical subdivision strip.
static void fire513(SceGxmContext *ctx,float time,Vec3 eye,Vec3 front,Vec3 right,Vec3 up){
    if(theme414!=1||!fe22.fire_count||!fe22.pic[3])return;
    unsigned available=vita2d_pool_free_space();
    if(available<=196640u)return;
    unsigned verts=(available-196640u)/sizeof(vita2d_texture_vertex);
    if(verts>LINEAR512)verts=LINEAR512;
    const unsigned budget=verts/(6*fe22.fire_count);
    if(!budget)return;
    unsigned max=0;
    for(unsigned i=0;i<fe22.fire_count;i++)
        max+=6u*(unsigned)clamp(fe22.fire[i].count,1,(float)budget);
    vita2d_texture_vertex *v=vita2d_pool_memalign(max*sizeof(*v),16);
    if(!v)return;
    unsigned n=0;
    for(unsigned i=0;i<fe22.fire_count;i++){
        const Fire513 *b=fe22.fire+i;
        unsigned limit=(unsigned)clamp(b->count,1,(float)budget),rows=(unsigned)clamp(b->rows,1,32);
        float life=fmaxf(.25f,b->fadeout+b->fadein);
        for(unsigned j=0;j<limit;j++){
            unsigned s=(i*257u+j+1u)*7u;
            float age=fmodf(time/life+noise513(s),1.f);
            float fade=fminf(1,life*fminf(age,1-age)/fmaxf(.01f,b->fadein));
            float size=(b->small+(b->large-b->small)*noise513(s+1))*fade;
            Vec3 center={b->p.x+b->dx*(noise513(s+2)*2-1),b->p.y+b->dy*(noise513(s+3)*2-1),b->p.z+age*life*b->vz};
            Vec3 delta=subtract(center,eye);
            float d=dot(delta,front);
            if(d<=4||fabsf(dot(delta,right))>d+size||fabsf(dot(delta,up))>.567f*d+size||size<1)continue;
            unsigned cell=(unsigned)(age*rows)%rows;
            static const unsigned corners[6]={0,1,2,2,1,3};
            for(unsigned k=0;k<6;k++){
                unsigned corner=corners[k],a=corner&1,bottom=corner>>1;
                float x=(a?.5f:-.5f)*size,y=(bottom?-.5f:.5f)*size;
                v[n++]=(vita2d_texture_vertex){center.x+x*right.x+y*up.x,center.y+x*right.y+y*up.y,
                    center.z+x*right.z+y*up.z,a?.996f:.004f,(cell+(bottom?.996f:.004f))/rows};
            }
        }
    }
    if(!n)return;
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_DISABLED);
    vita2d_set_blend_mode_add(0);
    sceGxmSetFragmentProgram(ctx,_vita2d_textureFragmentProgram);
    sceGxmSetFragmentTexture(ctx,0,&fe22.pic[3]->gxm_tex);
    sceGxmSetVertexStream(ctx,0,v);
    sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,fe22.idx,n);
    vita2d_set_blend_mode_add(0);
    sceGxmSetFragmentProgram(ctx,_vita2d_textureFragmentProgram);
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
}

/* Additive retail sprite subdivisions, projected in the same coordinate
 * system and depth buffer as the rotating Matinee props. No embedded images. */
extern SceGxmFragmentProgram *_vita2d_textureTintFragmentProgram;
extern const SceGxmProgramParameter *_vita2d_textureTintColorParam;
static void smoke518(SceGxmContext *ctx,float time,Vec3 eye,Vec3 front,Vec3 right,Vec3 up){
    if(theme414!=0||!fe22.pic[4])return;
    const Smoke518 *b=&fe22.smoke;
    if(!(b->life>0&&b->life<120&&b->rows>=1&&b->rows<=16&&b->count>=1&&b->count<=48))return;
    unsigned rows=(unsigned)b->rows,count=(unsigned)b->count;
    size_t bytes=count*12*sizeof(vita2d_texture_vertex);
    if(vita2d_pool_free_space()<bytes+196640u)return;
    vita2d_texture_vertex *v=vita2d_pool_memalign(bytes,16);
    if(!v)return;
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_DISABLED);
    vita2d_set_blend_mode_add(1);
    sceGxmSetFragmentProgram(ctx,_vita2d_textureTintFragmentProgram);
    sceGxmSetFragmentTexture(ctx,0,&fe22.pic[4]->gxm_tex);
    const float tau=6.28318530718f;
    unsigned drawn=0;
    for(unsigned j=0;j<count;j++){
        unsigned seed=j*71u+23u;
        float age=fmodf(time/b->life+(float)j/count,1.f),seconds=age*b->life;
        float fade=fminf(1,seconds/fmaxf(.001f,b->fadein));
        if(seconds>b->fadeout)fade*=clamp((b->life-seconds)/fmaxf(.001f,b->life-b->fadeout),0,1);
        float z=noise513(seed+1)*2-1,theta=tau*noise513(seed+2);
        float radius=b->radius+seconds*(b->radial0+(b->radial1-b->radial0)*noise513(seed+3));
        float r=radius*sqrtf(fmaxf(0,1-z*z));
        Vec3 center={b->p.x+r*cosf(theta),b->p.y+r*sinf(theta),
            b->p.z+z*radius+seconds*(b->vz0+(b->vz1-b->vz0)*noise513(seed+4))};
        float d=dot(subtract(center,eye),front);
        float size=(b->size0+(b->size1-b->size0)*noise513(seed+5))*(b->scale0+(b->scale1-b->scale0)*age);
        if(d<=4||size<=0||fade<.001f)continue;
        float angle=tau*(noise513(seed+6)*b->spin0+noise513(seed+7)*b->spin*seconds);
        float c=cosf(angle)*size,s=sinf(angle)*size;
        float frame=age*(rows-1),mix=b->blend>0?frame-floorf(frame):0;
        for(unsigned pass=0;pass<2;pass++){
            float weight=(pass?mix:1-mix)*fade;
            unsigned cell=(unsigned)frame+pass;
            if(weight<.003f||cell>=rows)continue;
            float tint[4]={0,0,0,1};
            for(unsigned k=0;k<3;k++)tint[k]=(k==0?.36f:.48f)*weight*(b->from[k]+(b->to[k]-b->from[k])*age);
            void *uniform=NULL;
            if(sceGxmReserveFragmentDefaultUniformBuffer(ctx,&uniform)<0||!uniform)continue;
            sceGxmSetUniformDataF(uniform,_vita2d_textureTintColorParam,0,4,tint);
            static const unsigned corners[6]={0,1,2,2,1,3};
            for(unsigned k=0;k<6;k++){
                unsigned corner=corners[k],a=corner&1,bottom=corner>>1;
                float dx=a?1.f:-1.f,dy=bottom?-1.f:1.f,x=dx*c-dy*s,y=dx*s+dy*c;
                v[drawn+k]=(vita2d_texture_vertex){center.x+x*right.x+y*up.x,center.y+x*right.y+y*up.y,
                    center.z+x*right.z+y*up.z,a?.996f:.004f,(cell+(bottom?.996f:.004f))/rows};
            }
            sceGxmSetVertexStream(ctx,0,v+drawn);
            sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,fe22.idx,6);
            drawn+=6;
        }
    }
    vita2d_set_blend_mode_add(0);
    sceGxmSetFragmentProgram(ctx,_vita2d_textureFragmentProgram);
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
}

static void draw_map512(float t){
    Vec3 eye,target;camera512(t,&eye,&target);
    Vec3 f=unit22(subtract(target,eye)),r=unit22((Vec3){-f.y,f.x,0}),u={-f.z*r.y,f.z*r.x,f.x*r.y-f.y*r.x};
    float a=960.f/544.f,k=fe22.clipFar75/(fe22.clipFar75-4.f);
    float m[16]={r.x,u.x*a,k*f.x,f.x,r.y,u.y*a,k*f.y,f.y,r.z,u.z*a,k*f.z,f.z,
        -dot(r,eye),-dot(u,eye)*a,-k*(dot(f,eye)+4.f),-dot(f,eye)};
    SceGxmContext *ctx=vita2d_get_context();
    sceGxmSetVertexProgram(ctx,_vita2d_textureVertexProgram);
    sceGxmSetFragmentProgram(ctx,_vita2d_textureFragmentProgram);
    void *uniform=NULL;
    if(sceGxmReserveVertexDefaultUniformBuffer(ctx,&uniform)<0||!uniform)return;
    sceGxmSetUniformDataF(uniform,_vita2d_textureWvpParam,0,16,m);
    sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_LESS);
    for(unsigned i=0;i<fe22.h.draws;i++){
        Draw512 *b=&fe22.batch[i];
        sceGxmSetFragmentTexture(ctx,0,&(b->image?b->image:fe22.pic[3])->gxm_tex);
        for(unsigned j=0;j<b->count;j+=LINEAR512){
            unsigned count=b->count-j;
            sceGxmSetVertexStream(ctx,0,fe22.v+b->first+j);
            int rc=sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,fe22.idx,count>LINEAR512?LINEAR512:count);
            if(rc<0){
                static int noted=0;
                if(!noted++){char msg[112];snprintf(msg,sizeof msg,"SCENE513 theme=%d batch=%u draw_error=0x%x",theme414,i,rc);runtime_console_line(msg);}
                sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_ALWAYS);return;
            }
        }
    }
    if(fe22.shadow75){
        // Identical positions, projection and depth. Only visible fragments
        // receive the interpolated black-alpha shadow, before particles/UI.
        extern SceGxmVertexProgram *_vita2d_colorVertexProgram;
        extern SceGxmFragmentProgram *_vita2d_colorFragmentProgram;
        extern const SceGxmProgramParameter *_vita2d_colorWvpParam;
        sceGxmSetVertexProgram(ctx,_vita2d_colorVertexProgram);
        sceGxmSetFragmentProgram(ctx,_vita2d_colorFragmentProgram);
        void *light_uniform=NULL;
        if(sceGxmReserveVertexDefaultUniformBuffer(ctx,&light_uniform)>=0 && light_uniform){
            sceGxmSetUniformDataF(light_uniform,_vita2d_colorWvpParam,0,16,m);
            sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_EQUAL);
            sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_DISABLED);
            for(unsigned j=0;j<fe22.h.vertices;j+=LINEAR512){
                unsigned count=fe22.h.vertices-j;
                sceGxmSetVertexStream(ctx,0,fe22.shadow75+j);
                if(sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,fe22.idx,count>LINEAR512?LINEAR512:count)<0){
                    static int noted75;
                    if(!noted75++)runtime_console_line("ROOM75 draw failed");
                    break;
                }
            }
            sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
            sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_LESS);
        }
        sceGxmSetVertexProgram(ctx,_vita2d_textureVertexProgram);
        sceGxmSetFragmentProgram(ctx,_vita2d_textureFragmentProgram);
        uniform=NULL;
        if(sceGxmReserveVertexDefaultUniformBuffer(ctx,&uniform)>=0 && uniform)
            sceGxmSetUniformDataF(uniform,_vita2d_textureWvpParam,0,16,m);
    }
    distance_fog75(fe22.distance75,4.f,fe22.clipFar75,1.f,1);
    // Fog uses clip space. Restore the Matinee transform before the
    // translucent effects, even when shadow mapping was not needed.
    if(fe22.distance75.end>0.f && (fe22.fire_count||fe22.h.images==5)){
        sceGxmSetVertexProgram(ctx,_vita2d_textureVertexProgram);
        sceGxmSetFragmentProgram(ctx,_vita2d_textureFragmentProgram);
        uniform=NULL;
        if(sceGxmReserveVertexDefaultUniformBuffer(ctx,&uniform)<0||!uniform){
            sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_ALWAYS);return;
        }
        sceGxmSetUniformDataF(uniform,_vita2d_textureWvpParam,0,16,m);
    }
    fire513(ctx,t,eye,f,r,u);
    smoke518(ctx,t,eye,f,r,u);
    sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_ALWAYS);
}
static void logo512(vita2d_texture *tex,float width,float y,float opacity){
    float z=width/vita2d_texture_get_width(tex);
    unsigned a=(unsigned)(clamp(opacity,0,1)*255.f);
    if(a)vita2d_draw_texture_tint_scale(tex,480-width*.5f,y-z*vita2d_texture_get_height(tex)*.5f,z,z,0xffffff|(a<<24));
}
static void front_back25(void){
    if(fe22.state!=1)return;
    uint64_t now=sceKernelGetProcessTimeWide();
    if(!fe22.start)fe22.start=now;
    float t=(float)(now-fe22.start)*.000001f;
    if(t>=fe22.h.loop && fe22.opening){fe22.opening=0;fe22.start=now;t=0;}
    if(!fe22.opening)t=fe22.h.loop+fmodf(t,fe22.h.end-fe22.h.loop);
    SceGxmContext *ctx=vita2d_get_context();
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_DISABLED);
    if(theme414==2)vita2d_draw_texture_scale(fe22.pic[3],0,0,960.f/vita2d_texture_get_width(fe22.pic[3]),544.f/vita2d_texture_get_height(fe22.pic[3]));
    if(theme414==0&&!fe22.flame_room){
        vita2d_texture *fire=fe22.pic[3];
        float w=vita2d_texture_get_width(fire),h=vita2d_texture_get_height(fire);
        vita2d_draw_texture_tint_scale(fire,-30,-24,1024/w,600/h,0xffffffff);
        vita2d_draw_texture_tint_scale_rotate(fire,480,272,1120/w,1120/h,t*.07854f,0x68ffffff);
    }
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
    draw_map512(t);
    if(theme414==2&&fe22.pic[4]){
        vita2d_texture *overlay=fe22.pic[4];
        vita2d_draw_texture_scale(overlay,0,0,960.f/vita2d_texture_get_width(overlay),544.f/vita2d_texture_get_height(overlay));
    }
    if(wide_glow28)solid(0,0,960,544,0x88000000);
    for(unsigned i=0;i<fe22.h.effects;i++){
        Overlay512 e=fe22.fx[i];
        float s=(t-e.at)/e.length;
        if(s<0||s>=1)continue;
        if(e.kind<2){solid(0,0,960,544,(unsigned)(255*(e.kind==0?1-s:s))<<24);continue;}
        float a=e.in>0?fminf(1,s/e.in):1;
        if(e.out>0)a=fminf(a,(1-s)/e.out);
        if(e.kind<=3)logo512(fe22.pic[(int)e.kind-2],960*e.size,272,a);
    }
}


static void front_actions418(int x,int y,int step,int size,int limit,int selected){
    const char *names[]={L27("Новая игра","New Game"),L27("Загрузить игру","Load Game"),
        boot_available51(3)?"Paradise Lost":L27("Достижения","Achievements"),L27("Опции","Options"),L27("Выход","Exit")};
    for(int i=0;i<5;i++)
        menu_text418(x,y+i*step,size,limit,.5f,i==selected?MENU_TEXT_SELECTED:MENU_TEXT_ACTION,(i!=2||boot_available51(3))&&(english27?fe22.labels[i][0]:fe22.ru513[i][0])?(english27?fe22.labels[i]:fe22.ru513[i]):names[i]);
}


/* ShellRootWindow.DrawTextEx: plain face, 2% insets, y=0.96.
   Draw straight over the scene. The touch affordances keep their larger hitboxes. */
static void note75b(float x,float y,float size,float limit,float anchor,unsigned color,const char *label){
    vita2d_texture *f=plain65?plain65:(plain418?plain418:font21);
    const unsigned char *w=plain65?widths65:(plain418?plain_widths418:advances);
    if(!f||!label||!*label)return;
    float span=0;
    for(const char *p=label;*p;)span+=w[glyph(&p)];
    if(span<=0)return;
    if(span*size>limit*23.f)size=limit*23.f/span;
    x-=anchor*span*size/23.f;
    drawtext27(f,w,x+1,y+1,size,0xb4191919u,label);
    drawtext27(f,w,x,y,size,color,label);
}
static void front_footer418(int warning,int selected){
    if(warning)return;
    static int loaded;
    static char tips[5][2][160];
    if(!loaded){
        loaded=1;
        load_plain65();
        Stream53c *stream=ui500_open(root500(),18,0);
        if(stream){
            if(ui500_read(tips,1,sizeof tips,stream)!=sizeof tips)memset(tips,0,sizeof tips);
            ui500_close(stream);
        }
    }
    const unsigned ink=0xff0a0ab4u;
    const int en91=portEnglish91();
    const unsigned selected91=0xff4ad8ff,muted91=0xffcbc8c7;
    note75b(788,8,18,42,0,muted91,PORT91("Порт","Port"));
    note75b(864,6,22,39,.5f,en91?muted91:selected91,"RU");
    note75b(897,7,19,12,.5f,muted91,"/");
    note75b(929,6,22,39,.5f,en91?selected91:muted91,"EN");
    note75b(19,518,17,360,0,ink,"Postal 2 - Vita Port v0.2.0");
    note75b(941,518,17,245,1,ink,"port by pronitar");
    if(can_theme52(1)||can_theme52(2)){
        const char *name=theme414==1?"Apocalypse Weekend":theme414==2?"Paradise Lost":PORT91("Классика","Classic");
        const char *status=theme_error414==1?PORT91("Нет данных заставки","Theme data missing"):
            theme_error414==2?PORT91("Выбор не сохранён","Theme not saved"):name;
        note75b(335,7,19,40,.5f,ink,"L");
        note75b(480,7,19,240,.5f,ink,status);
        note75b(625,7,19,40,.5f,ink,"R");
    }
    if(selected>=0&&selected<5&&(selected!=2||boot_available51(3))){
        for(int j=0;j<2;j++)note75b(224,398+18*j,19,512,0,0xffccccccu,tips[selected][j]);
    }
}



enum { SPLASH_WIDTH010=512, SPLASH_HEIGHT010=384 };
static const float warning_x010=120.f, warning_y010=2.f, warning_scale010=540.f/384.f;

static uint32_t splash_le32_010(const unsigned char *p){
    return (uint32_t)p[0]|((uint32_t)p[1]<<8)|((uint32_t)p[2]<<16)|((uint32_t)p[3]<<24);
}

/* The launcher uses opaque RGB, including the Russian BGRX file with zero X. */
static int decode_splash010(FILE *file,uint32_t *pixels){
    unsigned char header[54],palette[1024],row[SPLASH_WIDTH010*4];
    if(!pixels||fread(header,1,sizeof header,file)!=sizeof header
       ||header[0]!='B'||header[1]!='M'||splash_le32_010(header+14)!=40
       ||splash_le32_010(header+18)!=SPLASH_WIDTH010
       ||splash_le32_010(header+30)!=0||header[26]!=1||header[27]!=0)return 0;
    const uint32_t height=splash_le32_010(header+22);
    if(height!=SPLASH_HEIGHT010 && height!=(uint32_t)-SPLASH_HEIGHT010)return 0;
    const unsigned depth=header[28];
    if(header[29]||(depth!=8&&depth!=32))return 0;
    const unsigned colours=splash_le32_010(header+46);
    const unsigned entries=depth==8?(colours?colours:256):0;
    const uint32_t offset=splash_le32_010(header+10);
    if(entries>256||offset<sizeof header+4u*entries||offset>4096)return 0;
    if(entries&&fread(palette,4,entries,file)!=entries)return 0;
    if(fseek(file,(long)offset,SEEK_SET)!=0)return 0;
    const size_t stride=SPLASH_WIDTH010*(depth/8u);
    for(unsigned y=0;y<SPLASH_HEIGHT010;y++){
        if(fread(row,1,stride,file)!=stride)return 0;
        const unsigned out_y=height==SPLASH_HEIGHT010?SPLASH_HEIGHT010-1-y:y;
        uint32_t *out=pixels+out_y*SPLASH_WIDTH010;
        for(unsigned x=0;x<SPLASH_WIDTH010;x++){
            const unsigned char *bgr=row+4u*x;
            if(depth==8){
                if(row[x]>=entries)return 0;
                bgr=palette+4u*row[x];
            }
            out[x]=0xff000000u|((uint32_t)bgr[0]<<16)|((uint32_t)bgr[1]<<8)|bgr[2];
        }
    }
    return 1;
}

/* Identify the locale by visible pixels. The BMP encoding does not imply a language. */
static int splash_locale010(const uint32_t *pixels){
    uint32_t fingerprint=2166136261u;
    for(unsigned i=0;i<SPLASH_WIDTH010*SPLASH_HEIGHT010;i++){
        const uint32_t pixel=pixels[i];
        fingerprint=(fingerprint^((pixel>>16)&255u))*16777619u;
        fingerprint=(fingerprint^((pixel>>8)&255u))*16777619u;
        fingerprint=(fingerprint^(pixel&255u))*16777619u;
    }
    if(fingerprint==0x456bdb6eu)return 1;
    if(fingerprint==0x66bd5e70u)return 0;
    return -1;
}
static const char *const warning_en010[]={
    "This is a computer game and is meant solely for entertainment purposes.",
    "This game contains content and materials not recommended for children and/or those seeking to enhance or establish political careers.",
    "Running With Scissors believes violence and inappropriate actions belong in video games and not the real world, and insists that in no event should anyone attempt to recreate or mimic any of the actions, events or situations occurring in this game.",
};
static const char *const warning_ru010[]={
    "Это всего лишь компьютерная игра, и предназначена она исключительно для развлечения.",
    "Эта игра содержит материалы, которые не рекомендуются для детей и людей, стремящихся сделать политическую карьеру.",
    "Running With Scissors верят, что жестокость и неадекватные действия принадлежат исключительно к миру компьютерных игр, и не имеют никакого отношения к миру реальному. Мы категорически против того, чтобы кто-либо пытался подражать персонажам этой игры или воспроизводить действия, события или ситуации, имеющие в ней место.",
};

static vita2d_texture *splash010;
static int splash_language010=-1;
static char splash_path010[320];

static void close_splash010(void){
    if(splash010){
        vita2d_wait_rendering_done();
        vita2d_free_texture(splash010);
        splash010=NULL;
    }
    splash_language010=-1;
    splash_path010[0]=0;
}

static void open_splash010(void){
    char path[sizeof splash_path010];
    const int n=snprintf(path,sizeof path,"%s/System/Postal2Splash.bmp",root500());
    if(n<=0||(size_t)n>=sizeof path){close_splash010();return;}
    const int language=!!english27;
    if(language==splash_language010&&!strcmp(path,splash_path010))return;
    close_splash010();
    splash_language010=language;
    memcpy(splash_path010,path,(size_t)n+1);
    FILE *file=fopen(path,"rb");
    if(!file)return;
    vita2d_texture *texture=vita2d_create_empty_texture(SPLASH_WIDTH010,SPLASH_HEIGHT010);
    if(texture){
        uint32_t *pixels=vita2d_texture_get_datap(texture);
        if(decode_splash010(file,pixels)&&splash_locale010(pixels)==language){
            vita2d_texture_set_filters(texture,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
            splash010=texture;
        }else vita2d_free_texture(texture);
    }
    fclose(file);
}

static void warning_text010(float x,float y,float size,float anchor,const char *s){
    vita2d_texture *texture=fancy27?fancy27:font21;
    const unsigned char *widths=fancy27?widths27:advances;
    unsigned span=0;
    for(const char *p=s;*p;)span+=widths[glyph(&p)];
    x-=anchor*span*size/23.f;
    drawtext27(texture,widths,x+1.5f,y+2.f,size,0xff121031u,s);
    drawtext27(texture,widths,x-.55f,y-.55f,size,0xff7777c6u,s);
    drawtext27(texture,widths,x,y,size,0xff4545f2u,s);
}

static unsigned warning_paragraph010(const char *text,float y,float size,int paint){
    const unsigned char *widths=fancy27?widths27:advances;
    const float limit=592.f*23.f/size;
    char line[256];
    size_t used=0;
    unsigned span=0,lines=0;
    while(*text){
        const char *word=text;
        unsigned word_span=0;
        while(*text&&*text!=' ')word_span+=widths[glyph(&text)];
        const size_t bytes=(size_t)(text-word);
        while(*text==' ')text++;
        if(used&&(span+widths[0]+word_span>limit||used+1+bytes>=sizeof line)){
            line[used]=0;
            if(paint)warning_text010(184.f,y+lines*size*1.22f,size,0.f,line);
            lines++;
            used=span=0;
        }
        if(!bytes||bytes>=sizeof line)continue;
        if(used){line[used++]=' ';span+=widths[0];}
        memcpy(line+used,word,bytes);
        used+=bytes;
        span+=word_span;
    }
    if(used){
        line[used]=0;
        if(paint)warning_text010(184.f,y+lines*size*1.22f,size,0.f,line);
        lines++;
    }
    return lines;
}

static void warning_draw010(void){
    const float width=SPLASH_WIDTH010*warning_scale010;
    const float height=SPLASH_HEIGHT010*warning_scale010;
    if(splash010){
        vita2d_draw_texture_scale(splash010,warning_x010,warning_y010,warning_scale010,warning_scale010);
        return;
    }
    const uint32_t edge=0xff252598u;
    vita2d_draw_rectangle(warning_x010,warning_y010,width,3.f,edge);
    vita2d_draw_rectangle(warning_x010,warning_y010+height-3.f,width,3.f,edge);
    vita2d_draw_rectangle(warning_x010,warning_y010+3.f,3.f,height-6.f,edge);
    vita2d_draw_rectangle(warning_x010+width-3.f,warning_y010+3.f,3.f,height-6.f,edge);
    warning_text010(480.f,24.f,46.f,.5f,english27?"WARNING":"ВНИМАНИЕ");

    float size=23.f;
    for(;size>17.f;size-=1.f){
        unsigned en_lines=0,ru_lines=0;
        for(unsigned i=0;i<3;i++){
            en_lines+=warning_paragraph010(warning_en010[i],0.f,size,0);
            ru_lines+=warning_paragraph010(warning_ru010[i],0.f,size,0);
        }
        const unsigned lines=en_lines>ru_lines?en_lines:ru_lines;
        if(lines*size*1.22f+32.f<=416.f)break;
    }
    const char *const *paragraphs=english27?warning_en010:warning_ru010;
    float y=96.f;
    for(unsigned i=0;i<3;i++)y+=warning_paragraph010(paragraphs[i],y,size,1)*size*1.22f+16.f;
}

static void front22(int warning,int selected){
    if(warning)open_splash010();else close_splash010();
    if(!warning)menu_assets49();
    // PL submits more than 360k vertices. Finish the preceding scene before
    // resetting the common dynamic vertex pool for its sky, type and overlays.
    if(!warning&&theme414==2)vita2d_wait_rendering_done();
    begin(NULL,960,544,0xff000000);
    if(warning){
        warning_draw010();
    }else{
        front_back25();
        if(!fe22.opening){
            vita2d_texture *title74b=fe22.pic[2]?fe22.pic[2]:logo21;
            if(title74b)logo512(title74b,theme414?336.f:284.f,theme414?140.f:164.f,1.f);
            front_actions418(480,204,39,26,550,selected);
            front_footer418(0,selected);
        }
    }
    finish21(1);
    if(!warning)audio_theme414(theme414);
}
