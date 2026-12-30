/* Per-frame immutable buffer, generated from the active Fx.u emitters. */
typedef struct {
    Vec3 p,n;
    float w,h,alpha;
    unsigned tile,row,rows,direction;
} Foam62;
_Static_assert(sizeof(Foam62)==52,"foam sprite ABI");
static Foam62 foam62[256];
void scene_foam62(const Foam62 *src,unsigned count){
    foam_count62=count<=256?count:0;
    if(foam_count62)memcpy(foam62,src,foam_count62*sizeof(*src));
}
static void draw_foam62(Vec3 eye,Vec3 front,Vec3 right,Vec3 up){
    if(!extra_fx57||!foam_count62)return;
    const unsigned reserve=196608u+32768u;
    unsigned bytes=foam_count62*6*sizeof(vita2d_texture_vertex);
    if(vita2d_pool_free_space()<reserve+bytes+16)return;
    vita2d_texture_vertex *v=vita2d_pool_memalign(bytes,16);
    if(!v)return;
    unsigned n=0;
    vita2d_set_blend_mode_add(1);
    for(unsigned anth=0;anth<3;anth++)for(unsigned bin=1;bin<=12;bin++){
        unsigned start=n;
        for(unsigned i=0;i<foam_count62;i++){
            Foam62 m=foam62[i];
            if((unsigned)(m.alpha*12.f+.5f)!=bin || m.rows<1 || m.rows>16 || m.row>=m.rows || m.tile>12 || (m.tile<10?0u:m.tile==12?2u:1u)!=anth)continue;
            Vec3 d=subtract(m.p,eye);
            if(dot(d,d)>810000.f||dot(d,front)<-2.f*m.h)continue;
            Vec3 x=right,y=up;
            if(m.direction==4){
                float k=1.f/(1.f+m.n.z);
                x=(Vec3){1.f-m.n.x*m.n.x*k,-m.n.x*m.n.y*k,-m.n.x};
                y=(Vec3){x.y,1.f-m.n.y*m.n.y*k,-m.n.y};
            }else if(m.direction==1){
                y=(Vec3){0.f,0.f,1.f};
            }
            float t=(64.f*m.row/m.rows)/63.f,b=(64.f*(m.row+1)/m.rows-1.f)/63.f;
            card57(v,&n,add414(m.p,y,m.h),add414(m.p,y,-m.h),x,m.w,m.tile,t,b);
        }
        unsigned rgb=(bin*255u+6u)/12u;
        unsigned tint=rgb*0x010101u;
        if(anth==1){
            float a=bin/12.f;
            float k=a>.2f?(a-.2f)*1.25f:0.f;
            tint=(unsigned)(a>.2f?128.f+127.f*k:640.f*a)|((unsigned)(a>.2f?16.f+84.f*k:80.f*a)<<8);
        }else if(anth==2){
            tint=(78+177*bin/12)|((58+70*bin/12)<<8)|((31-31*bin/12)<<16);
        }
        if(n>start)vita2d_draw_array_textured(extra_fx57,SCE_GXM_PRIMITIVE_TRIANGLES,v+start,n-start,0xff000000u|tint);
    }
    vita2d_set_blend_mode_add(0);
}



