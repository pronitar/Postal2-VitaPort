/* Small depth-tested particle batch driven by the current level's live emitters. */
typedef struct {float x,y,z;int32_t floor;} SprayPoint210;
static SprayPoint210 sources210[64];
static unsigned count210;
static float phase210;
static uint64_t clock210;
void scene_spray210(const SprayPoint210 *src,unsigned n){
    count210=n>64?64:n;
    if(count210)memcpy(sources210,src,count210*sizeof(*src));
    else clock210=0;
}
static float unit210(unsigned i){
    i^=i>>16;i*=0x7feb352du;i^=i>>15;i*=0x846ca68bu;i^=i>>16;
    return (i&65535u)*(1.0f/65536.0f);
}
static void draw_spray210(Vec3 eye,Vec3 front,Vec3 right){
    if(!count210)return;
    uint64_t now=sceKernelGetProcessTimeWide();
    if(clock210)phase210+=clamp((now-clock210)*.000001f,0.f,.1f);
    else phase210=0;
    clock210=now;
    enum { max_vertices=4608 };
    unsigned bytes=max_vertices*sizeof(vita2d_color_vertex);
    if(vita2d_pool_free_space()<bytes+196608u)return;
    vita2d_color_vertex *dst=vita2d_pool_memalign(bytes,16);
    if(!dst)return;
    unsigned n=0;
    for(unsigned i=0;i<count210;i++){
        SprayPoint210 src=sources210[i];
        Vec3 p={src.x,src.y,src.z},d=subtract(p,eye);
        float dist2=dot(d,d),z=src.z-eye.z;
        if(!isfinite(dist2)||dist2>950.f*950.f||dot(d,front)<-270.f)continue;
        if(src.floor?(z>35.f||z< -255.f):(z< -35.f||z>270.f))continue;
        unsigned drops=dist2<390.f*390.f?80:32;
        if(src.floor)drops/=4;
        for(unsigned j=0;j<drops && n+6<=max_vertices;j++){
            unsigned key=i*7919u+j*29u;
            float age=phase210+unit210(key)*.70f;
            float life=src.floor?.35f:.65f+.10f*unit210(key+1);
            unsigned cycle=(unsigned)(age/life);
            float t=age-cycle*life;
            key+=cycle*131u;
            float vx=384.f*(unit210(key+2)-.5f),vy=384.f*(unit210(key+3)-.5f);
            float x=p.x+vx*(src.floor?.62f:t),y=p.y+vy*(src.floor?.62f:t);
            float h=p.z+(src.floor?1.5f:-400.f*t*t);
            float sx=right.x*.70f,sy=right.y*.70f,ex=vx*.012f,ey=vy*.012f,ez=-2.f-9.6f*t;
            uint32_t col=0x9ffff2d3u;
            if(src.floor){
                sx=1.f+10.f*t;sy=ex=ez=0.f;ey=1.1f;col=0x63ffe1bbu;
            }
            vita2d_color_vertex a={x-sx,y-sy,h,col},b={x+sx,y+sy,h,col};
            vita2d_color_vertex c={x-sx+ex,y-sy+ey,h+ez,col},e={x+sx+ex,y+sy+ey,h+ez,col};
            dst[n++]=a;dst[n++]=b;dst[n++]=c;dst[n++]=c;dst[n++]=b;dst[n++]=e;
        }
    }
    if(n){
        sceGxmSetFrontDepthFunc(vita2d_get_context(),SCE_GXM_DEPTH_FUNC_LESS);
        sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
        vita2d_draw_array(SCE_GXM_PRIMITIVE_TRIANGLES,dst,n);
        sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
    }
}
