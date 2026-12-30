// Direct current-map block owned by Rust for the duration of world500_accept.
// This module shares scene's view projection but never changes its PVS6 buffers.
typedef struct {
    uint32_t id,hidden;
    Vec3 pos;
    int32_t angle[3];
} W22Pose;
typedef struct {
    W22Pose pose;
    uint32_t first,n,mat,glass;
    float radius;
} W22Section;
_Static_assert(sizeof(W22Section)==52 && sizeof(vita2d_texture_vertex)==20,"world22 layout");
static W22Pose boards41[48];
static unsigned board_count41;
static W22Section w22parts[512];
static unsigned w22count, w25hint[512];
static unsigned char requires_actor42[512];
static vita2d_texture w22tex[112];
static vita2d_texture_vertex *w22mesh;
static SceUID w22uid;

// W22 imports a closed translucent sash as two opposing skins. The back
// skin belongs to the reverse view. Keep the four narrow edge strips.
typedef struct {float mid;unsigned first;int sign;} Pane76;
static Pane76 pane76[512];
static void pair_panes76(unsigned count){
    memset(pane76,0,sizeof pane76);
    for(unsigned i=1;i<count;i++){
        const W22Section *back=w22parts+i-1,*front=w22parts+i;
        if(front->pose.id!=back->pose.id||front->glass!=2||back->glass!=2||
           front->mat==back->mat||front->n<6||back->n<=front->n||
           front->n%3||back->n%3)continue;
        const vita2d_texture_vertex *a=w22mesh+back->first,*b=w22mesh+front->first;
        float x=a->x,y=b->x;
        if(!isfinite(x)||!isfinite(y)||fabsf(x-y)<.01f)continue;
        int valid=1;
        float area[2]={0};
        for(unsigned j=0;j<front->n;j+=3){
            for(unsigned k=0;k<2;k++){
                const vita2d_texture_vertex *v=(k?b:a)+j;
                for(unsigned l=0;l<3;l++)if(fabsf(v[l].x-(k?y:x))>.01f)valid=0;
                area[k]+=fabsf((v[1].y-v[0].y)*(v[2].z-v[0].z)-(v[1].z-v[0].z)*(v[2].y-v[0].y));
            }
        }
        if(!valid||area[0]<16.f||fabsf(area[0]-area[1])>.001f*area[0])continue;
        for(unsigned j=front->n;j<back->n;j+=3){
            const vita2d_texture_vertex *v=a+j;
            unsigned mask=0;
            for(unsigned l=0;l<3;l++){
                if(fabsf(v[l].x-x)<.01f)mask|=1;
                if(fabsf(v[l].x-y)<.01f)mask|=2;
            }
            if(mask!=3)valid=0;
        }
        if(!valid)continue;
        int dir=x>y?1:-1;
        pane76[i-1]=(Pane76){(x+y)*.5f,front->n,dir};
        pane76[i]=(Pane76){(x+y)*.5f,front->n,-dir};
    }
}
static unsigned pane_start76(unsigned slot,Vec3 eye){
    Pane76 p=pane76[slot];
    if(!p.sign)return 0;
    const W22Pose *s=&w22parts[slot].pose;
    float pitch=(int16_t)s->angle[0]*(6.28318530718f/65536.f);
    float yaw=(int16_t)s->angle[1]*(6.28318530718f/65536.f);
    Vec3 d=subtract(eye,s->pos);
    float side=(d.x*cosf(yaw)+d.y*sinf(yaw))*cosf(pitch)+d.z*sinf(pitch);
    return (side>=p.mid?1:-1)==p.sign?0:p.first;
}

static void world22_release(void){
    board_count41=w22count=0;
    if(w22mesh)gpu_free(w22uid);
    w22mesh=NULL;
}
extern int world500_read(const char*,int,const char*,int (*)(const unsigned char*,size_t));
static int world500_accept(const unsigned char *data,size_t len){
    uint32_t h[3];
    if(len<12)goto bad;
    memcpy(h,data,12);
    if(h[0]>512 || h[1]>150000 || !h[2] || h[2]>112 ||
       len!=12u+52u*h[0]+20u*h[1]+8192u*h[2])goto bad;
    data+=12;
    memcpy(w22parts,data,52u*h[0]);data+=52u*h[0];
    for(unsigned i=0;i<h[0];i++){
        W22Section *s=w22parts+i;
        if(s->first>h[1] || !s->n || s->n%3 || s->n>h[1]-s->first ||
           s->mat>=h[2] || s->glass>2 || !(s->radius>=0 && s->radius<1e6f))goto bad;
    }
    unsigned bytes=h[1]*sizeof(*w22mesh),base=(bytes+4095u)&~4095u;
    w22mesh=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_RW_UNCACHE,base+8192*h[2],4096,
                      SCE_GXM_MEMORY_ATTRIB_READ,&w22uid);
    if(!w22mesh)goto bad;
    memcpy(w22mesh,data,bytes);data+=bytes;
    unsigned char mask41[112]={0};
    for(unsigned i=0;i<h[0];i++)if(w22parts[i].glass==2)mask41[w22parts[i].mat]=1;
    for(unsigned i=0;i<h[2];i++){
        void *buf=(unsigned char*)w22mesh+base+8192*i;
        vita2d_texture *t=w22tex+i;
        memcpy(buf,data,8192);data+=8192;
        if(
           sceGxmTextureInitLinear(&t->gxm_tex,buf,mask41[i]?SCE_GXM_TEXTURE_FORMAT_A4R4G4B4:SCE_GXM_TEXTURE_FORMAT_R5G6B5,64,64,0)<0)goto bad;
        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
    }
    // The converter initially hides DayBlocker and PropBreakable until the VM confirms them.
    for(unsigned i=0;i<h[0];i++)requires_actor42[i]=w22parts[i].pose.hidden!=0;
    pair_panes76(h[0]);
    w22count=h[0];
    return 1;
bad:
    world22_release();
    return 0;
}

static int world22_load(const char *map){
    world22_release();
    return world500_read(root500(),campaign27==3,map,world500_accept);
}

// VM snapshot includes hidden and deleted actors. Removed windows stay hidden.
static void scenery_sync41(const W22Pose *poses,uint32_t count);
void world22_sync(const W22Pose *poses,uint32_t count,const W22Pose *boards,unsigned n){
    board_count41=n>48?48:n;
    if(board_count41)memcpy(boards41,boards,board_count41*sizeof(W22Pose));
    scenery_sync41(poses,count);
    for(unsigned i=0;i<w22count;i++){
        W22Pose *dst=&w22parts[i].pose;
        unsigned index=w25hint[i];
        if(index<count&&poses[index].id==dst->id){*dst=poses[index];continue;}
        if(requires_actor42[i])dst->hidden=1;
        for(unsigned j=0;j<count;j++){
            if(dst->id==poses[j].id){w25hint[i]=j;*dst=poses[j];break;}
        }
    }
}

// p2_math::axes_at, in Unreal rotator units. Transform each mesh by its matrix
// on the GPU so moving doors share the same read-only vertex buffer.
static void world22_matrix(const float *view,const W22Pose *pose){
    const float turn=6.28318530718f/65536.f;
    float p=(int16_t)pose->angle[0]*turn,y=(int16_t)pose->angle[1]*turn,r=(int16_t)pose->angle[2]*turn;
    float sp=sinf(p),cp=cosf(p),sy=sinf(y),cy=cosf(y),sr=sinf(r),cr=cosf(r);
    Vec3 axes[4]={{cp*cy,cp*sy,sp},{sr*sp*cy-cr*sy,sr*sp*sy+cr*cy,-sr*cp},
        {-(cr*sp*cy+sr*sy),cy*sr-cr*sp*sy,cr*cp},pose->pos};
    for(unsigned i=0;i<4;i++)for(unsigned j=0;j<4;j++){
        Vec3 a=axes[i];
        _vita2d_ortho_matrix[4*i+j]=a.x*view[j]+a.y*view[j+4]+a.z*view[j+8]+(i==3?view[j+12]:0);
    }
}
// A single set of textured USX sections shared by all live DoorBoard poses.
static void draw_boards41(const float *view,Vec3 eye,Vec3 f,Vec3 right,Vec3 up){
    for(unsigned j=0;j<w22count;j++){
        const W22Section *s=&w22parts[j];
        if(s->pose.id!=0x63424f41u)continue;
        for(unsigned i=0;i<board_count41;i++){
            const W22Pose *p=&boards41[i];
            Vec3 d=subtract(p->pos,eye);
            float z=dot(d,f),r=s->radius;
            if(p->hidden || z+r<near_plane || z-r>far_plane || fabsf(dot(d,right))>z+1.415f*r ||
               fabsf(dot(d,up))*(960.f/544.f)>z+2.16f*r)continue;
            world22_matrix(view,p);
            vita2d_draw_array_textured(w22tex+s->mat,SCE_GXM_PRIMITIVE_TRIANGLES,w22mesh+s->first,s->n,0xffffffffu);
        }
    }
    memcpy(_vita2d_ortho_matrix,view,16*sizeof(float));
}
static unsigned leaf_until416(unsigned i,unsigned n,float z,const float *view);
static void world22_draw(Vec3 eye,Vec3 f,Vec3 right,Vec3 up,unsigned glass,unsigned leaves){
    unsigned next=0;
    float view[16];
    memcpy(view,_vita2d_ortho_matrix,sizeof view);
    if(!glass&&board_count41)draw_boards41(view,eye,f,right,up);
    // Back-to-front for glass and masked panels. Transparent pixels must
    // neither occlude opaque objects nor erase another panel behind them.
    static uint16_t order42[512];
    static float depth42[512];
    unsigned count=0;
    for(unsigned i=0;i<w22count;i++){
        W22Section *s=w22parts+i;
        if(s->pose.id==0x63424f41u || (s->glass!=0)!=glass || s->pose.hidden)continue;
        Vec3 d=subtract(s->pose.pos,eye);
        float z=dot(d,f),r=s->radius;
        if(z+r<near_plane || z-r>far_plane || fabsf(dot(d,right))>z+1.415f*r ||
           fabsf(dot(d,up))*(960.f/544.f)>z+2.16f*r)continue;
        unsigned k=count++;
        while(glass&&k&&depth42[k-1]<z){
            depth42[k]=depth42[k-1];order42[k]=order42[k-1];k--;
        }
        order42[k]=i;depth42[k]=z;
    }
    if(glass&&(count||leaves))sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
    for(unsigned i=0;i<count;i++){
        if(next<leaves)next=leaf_until416(next,leaves,depth42[i],view);
        if(glass)fog_until79b(depth42[i]);
        W22Section *s=w22parts+order42[i];
        world22_matrix(view,&s->pose);
        unsigned tint=s->glass==1?0x58ffffffu:0xffffffffu;
        // The breakable pallet and the two shelf boxes in the original staff room.
        if(road_map48 && s->pose.pos.x>=-7375 && s->pose.pos.x<=-6992 &&
           s->pose.pos.y>=-2984 && s->pose.pos.y<=-2432 &&
           s->pose.pos.z>=-3745 && s->pose.pos.z<=-3464){
            if(s->pose.id==1893425337u)tint=0xff413b38u;
            if(s->pose.id==2086926609u||s->pose.id==1919841967u)tint=0xff969997u;
        }
        for(unsigned j=pane_start76(order42[i],eye);j<s->n;){
            unsigned n=s->n-j;
            if(n>4095)n=4095;
            vita2d_draw_array_textured(w22tex+s->mat,SCE_GXM_PRIMITIVE_TRIANGLES,
                w22mesh+s->first+j,n,tint);
            j+=n;
        }
    }
    if(next<leaves)leaf_until416(next,leaves,-INFINITY,view);
    if(glass&&(count||leaves))sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
    memcpy(_vita2d_ortho_matrix,view,sizeof view);
}



