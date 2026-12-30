/* Direct array of retail emitter slots. Texture order is shared with native57(16). */
static vita2d_texture *extra_fx57,*smoke_sheet57;
static Emitter421 torso57,smoke57;
static Emitter421 beams57[2],body57,sparks57,ripples57[3][3];
static void fx_init57(void){
    memset(beams57,0,sizeof beams57);memset(ripples57,0,sizeof ripples57);
    torso57=smoke57=body57=sparks57=(Emitter421){0};
    if(extra_fx57)return;
    Stream53c *stream=ui500_open(root500(),16,0);
    if(!stream)return;
    vita2d_texture *t=vita2d_create_empty_texture(256,256);
    if(t&&ui500_read(vita2d_texture_get_datap(t),4,256*256,stream)==256*256){
        extra_fx57=t;
        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    }else if(t)vita2d_free_texture(t);
    if(!smoke_sheet57){
        t=vita2d_create_empty_texture(64,256);
        if(t&&ui500_read(vita2d_texture_get_datap(t),4,64*256,stream)==64*256){
            smoke_sheet57=t;
            vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        }else if(t)vita2d_free_texture(t);
    }
    ui500_close(stream);
}
static void fx_class57(const Emitter421 *e){
    if(!strcasecmp(e->owner,"FireTorsoEmitter")&&e->rows==4&&e->rate>=1&&e->rate<=1000){
        const char *leaf=strrchr(e->texture,'.');leaf=leaf?leaf+1:e->texture;
        if(e->style==6&&!strcasecmp(leaf,"firegroup3"))torso57=*e;
        if(e->style==1&&!strcasecmp(leaf,"smoke5"))smoke57=*e;
    }
    if(e->slot>=3)return;
    if(!strcasecmp(e->owner,"ShockerLightning")&&e->slot<2)beams57[e->slot]=*e;
    if(!strcasecmp(e->owner,"ShockerPawnLightning")&&!e->slot)body57=*e;
    if(!strcasecmp(e->owner,"ShockerSparks")&&!e->slot)sparks57=*e;
    const char *names[]={"GasRippleEmitter","UrineRippleEmitter","PukeRippleEmitter"};
    for(unsigned k=0;k<3;k++)if(!strcasecmp(e->owner,names[k]))ripples57[k][e->slot]=*e;
}
static int tile57(const char *path){
    const char *names[]={"lightning6","blast1","fluidripple","bubbles","waterblobs","Bubble","pukesplat","softwhitedot"};
    const char *leaf=strrchr(path,'.');leaf=leaf?leaf+1:path;
    for(int k=0;k<8;k++)if(!strcmp(leaf,names[k]))return k;
    return -1;
}
static void card57(vita2d_texture_vertex *v,unsigned *n,Vec3 a,Vec3 b,Vec3 side,float width,int tile,float v0,float v1){
    float x=((tile%4)*64+.5f)/256.f,y=((tile/4)*64+.5f)/256.f;
    float l=x,r=x+63.f/256.f,t=y+v0*(63.f/256.f),u=y+v1*(63.f/256.f);
    Vec3 p=add414(a,side,-width),q=add414(a,side,width),s=add414(b,side,-width),z=add414(b,side,width);
    vita2d_texture_vertex rect[]={{p.x,p.y,p.z,l,t},{q.x,q.y,q.z,r,t},{s.x,s.y,s.z,l,u},{z.x,z.y,z.z,r,u}};
    const int ix[]={0,1,2,2,1,3};
    for(int i=0;i<6;i++)v[(*n)++]=rect[ix[i]];
}
static uint32_t tint421(const Emitter421 *,float);
static float size421(const Emitter421 *,float);
static float range421(const float *,unsigned);
static void fx_layer57(const Emitter421 *p,Vec3 origin,const Vec3 axis[3],Vec3 right,Vec3 up,
                       float tm,unsigned seed,unsigned reserve,int surface){
    if(!extra_fx57||!p->rows||!p->max_particles||!(p->life[1]>.001f))return;
    int tile=tile57(p->texture);
    if(tile<0)return;
    unsigned points=p->points>1?p->points:2;
    if(points>32||p->max_particles>256)return;
    unsigned count=p->max_particles;
    if(p->rate>0.f)count=(unsigned)fminf(count,ceilf(p->rate*p->life[1]));
    if(!count)return;
    const unsigned per=6*(points-1),bytes=count*per*sizeof(vita2d_texture_vertex);
    if(vita2d_pool_free_space()<bytes+reserve+16)return;
    vita2d_texture_vertex *verts=vita2d_pool_memalign(bytes,16);
    if(!verts)return;
    unsigned n=0;
    if(p->style==6)vita2d_set_blend_mode_add(1);
    unsigned bins=(p->color_count||p->flags&3)?4:1;
    for(unsigned bin=0;bin<bins;bin++){
    unsigned start=n;
    for(unsigned i=0;i<count;i++){
        unsigned key=seed*719+i*131+p->slot;
        const float life=range421(p->life,key),f=tm/life+(float)i/count;
        float age=f-floorf(f);
        if((unsigned)(age*bins)!=bin)continue;
        key+=(unsigned)floorf(f)*1949u;
        float width=range421(p->size,key+1)*size421(p,age);
        if(!isfinite(width)||width<=.001f||width>512.f)continue;
        Vec3 a=origin,velocity={0};
        for(int k=0;k<3;k++){
            a=add414(a,axis[k],p->offset[k]+range421(p->location+2*k,key+2+k));
            velocity=add414(velocity,axis[k],range421(p->velocity+2*k,key+5+k));
        }
        if(p->points>1){
            float len=sqrtf(dot(velocity,velocity));
            if(len<.0001f)continue;
            float distance=range421(p->beam,key+9);
            Vec3 last=a;
            for(unsigned j=1;j<points;j++){
                float u=(float)j/(points-1);
                Vec3 end=add414(a,velocity,u*distance/len);
                if(j+1<points)for(int k=0;k<3;k++){
                    float noise=range421(p->low+2*k,key+j*11+k)+range421(p->high+2*k,key+j*13+3+k);
                    end=add414(end,axis[k],noise);
                }
                Vec3 delta=subtract(end,last);
                float rx=dot(delta,right),uy=dot(delta,up),norm=sqrtf(rx*rx+uy*uy);
                Vec3 side=norm>.0001f?add414(add414((Vec3){0},right,uy/norm),up,-rx/norm):right;
                card57(verts,&n,last,end,side,width,tile,(float)(j-1)/(points-1),u);
                last=end;
            }
        }else{
            float time=age*life;
            a=add414(a,velocity,time);
            a=add414(a,(Vec3){p->accel[0],p->accel[1],p->accel[2]},.5f*time*time);
            if(surface)a=add414(a,axis[2],1.f);
            /* Each sprite uses one frame of the original sheet. The random
               subdivision stays fixed until the particle respawns. */
            unsigned rows=p->rows?p->rows:1,cols=p->cols?p->cols:1;
            if(rows>64||cols>64)continue;
            unsigned frames=rows*cols;
            unsigned index=(p->flags&4)?(unsigned)(unit210(key+39)*frames):(unsigned)(age*frames);
            if(index>=frames)index=frames-1;
            unsigned row=index/cols,col=index%cols;
            float v0=(64.f*row/rows)/63.f,v1=(64.f*(row+1)/rows-1.f)/63.f;
            unsigned from61=n;
            card57(verts,&n,add414(a,up,-width),add414(a,up,width),right,width,tile,v0,v1);
            if(cols>1){
                float base=((tile%4)*64.f+.5f)/256.f;
                for(unsigned j=from61;j<n;j++){
                    float side=(verts[j].u-base)*(256.f/63.f);
                    verts[j].u=base+(64.f*col/cols+side*(64.f/cols-1.f))/256.f;
                }
            }
        }
    }
        uint32_t tint=tint421(p,((float)bin+.5f)/bins);
        if((tint>>24)&&n>start)vita2d_draw_array_textured(extra_fx57,SCE_GXM_PRIMITIVE_TRIANGLES,verts+start,n-start,tint);
    }
    if(p->style==6)vita2d_set_blend_mode_add(0);
}
extern uint32_t view_beam57(Vec3 *);
extern uint32_t view_flash63(float *);
static void muzzle63(void){
    float f[6];
    if(!extra_fx57||!view_flash63(f)||vita2d_pool_free_space()<65536u+512u)return;
    vita2d_texture_vertex *v=vita2d_pool_memalign(6*sizeof(*v),16);
    if(!v)return;
    Vec3 c={f[0],f[1],f[2]};
    float a=(f[5]-.5f)*.62831853f;
    Vec3 up={0,-sinf(a),cosf(a)},right={0,cosf(a),sinf(a)};
    unsigned n=0;
    card57(v,&n,add414(c,up,f[3]),add414(c,up,-f[3]),right,f[3],13,0,1);
    sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
    vita2d_set_blend_mode_add(1);
    unsigned b=(unsigned)(255.f*clamp(f[4],0,1));
    vita2d_draw_array_textured(extra_fx57,SCE_GXM_PRIMITIVE_TRIANGLES,v,n,0xff000000u|0x010101u*b);
    vita2d_set_blend_mode_add(0);
    sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
}
static void weapon_effect57(void){
    muzzle63();
    Vec3 socket[4];
    if(!extra_fx57||!view_beam57(socket))return;
    float tm=phase30();
    sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
    for(int i=0;i<2;i++)fx_layer57(&beams57[i],socket[0],socket+1,(Vec3){0,1,0},(Vec3){0,0,1},tm,0,102400,0);
    sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
}
static void world_effects57(Vec3 eye,Vec3 front,Vec3 right,Vec3 up){
    if(!extra_fx57)return;
    float tm=phase30();
    const Vec3 basis[3]={{1,0,0},{0,1,0},{0,0,1}};
    unsigned added=0;
    for(unsigned i=0;i<fx30.count&&i<32;i++){
        FxEmitter30 e=fx30.emit[i];
        if(!(e.flags&((1u<<21)|(7u<<23))))continue;
        Vec3 d=subtract(e.pos,eye);
        if(dot(d,front)<-100.f||dot(d,d)>810000.f)continue;
        if(!added++)sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
        if(e.flags&(1u<<21)){
            const Emitter421 *p=(e.flags&(1u<<22))?&body57:&sparks57;
            fx_layer57(p,e.pos,basis,right,up,tm,e.id,196608,0);
        }else{
            int g=(e.flags&(1u<<23))?0:(e.flags&(1u<<24))?1:2;
            Vec3 z=e.hit;
            if(z.z<.55f||fabsf(dot(z,z)-1.f)>.002f)z=basis[2];
            float k=1.f/(1.f+z.z);
            Vec3 axes[3]={{1-z.x*z.x*k,-z.x*z.y*k,-z.x},{-z.x*z.y*k,1-z.y*z.y*k,-z.y},z};
            for(int j=0;j<3;j++){
                const Emitter421 *p=&ripples57[g][j];
                int floor=p->direction||!j;
                fx_layer57(p,e.pos,axes,floor?axes[0]:right,floor?axes[1]:up,tm,e.id,196608,floor);
            }
        }
    }
    if(added)sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
}
