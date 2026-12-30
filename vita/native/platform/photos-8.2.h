/* Actor positions and the two-state material are supplied by the active VM.
   No checks on fluid colour, hit duration or event sequence in the renderer. */
typedef struct { Vec3 p[4]; uint32_t tile; } WallCard415;
_Static_assert(sizeof(WallCard415)==52,"photo pose ABI");
static vita2d_texture *pictures415,*officeTitle64;
static unsigned picture_count415;
static WallCard415 pictures_live415[23];
void photo_sync415(const WallCard415 *cards,unsigned n){
    picture_count415=(n<=23 && cards)?n:0;
    if(picture_count415)memcpy(pictures_live415,cards,n*sizeof(*cards));
}
static void photos_free415(void){
    if(pictures415)vita2d_free_texture(pictures415);
    if(officeTitle64)vita2d_free_texture(officeTitle64);
    officeTitle64=NULL;pictures415=NULL;picture_count415=0;
}
static void photos_load415(const char *map){
    if(strcasecmp(map,"rwsblock")||campaign27==3)return;
    extern const char *root500(void); extern int office_materials64(const char *,uint16_t *dst,uint32_t *sign);
    vita2d_texture *im=vita2d_create_empty_texture_format(1024,768,SCE_GXM_TEXTURE_FORMAT_R5G6B5);
    if(!im){runtime_console_line("RWS64 no picture texture");return;}
    vita2d_texture *sign=vita2d_create_empty_texture_format(256,128,SCE_GXM_TEXTURE_FORMAT_A8B8G8R8);
    if(!sign){vita2d_free_texture(im);runtime_console_line("RWS64 no title texture");return;}
    int n=office_materials64(root500(),vita2d_texture_get_datap(im),vita2d_texture_get_datap(sign));
    if(n<=0){vita2d_free_texture(sign);vita2d_free_texture(im);runtime_console_line("RWS64 no picture materials");return;}
    vita2d_texture_set_filters(im,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    vita2d_texture_set_filters(sign,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    pictures415=im;officeTitle64=sign;
}
static void photos_draw415(Vec3 eye,Vec3 front){
    if(!pictures415||!picture_count415)return;
    Vec3 d=subtract((Vec3){-6076,255,-342},eye);
    if(dot(d,d)>1600.f*1600.f||dot(d,front)<-270.f||eye.x>-6075.f)return;
    unsigned size=picture_count415*6*sizeof(vita2d_texture_vertex);
    if(vita2d_pool_free_space()<196640u+size)return;
    vita2d_texture_vertex *v=vita2d_pool_memalign(size,16);
    if(!v)return;
    unsigned used=0;vita2d_texture_vertex *banner64=NULL;
    for(unsigned i=0;i<picture_count415;i++){
        const WallCard415 *card=&pictures_live415[i];
        unsigned t=card->tile;
        if(t>=48||t%24>=23)continue;
        float u=(t%8)*128.f+.5f,y=(t/8)*128.f+.5f;
        const unsigned order[6]={0,1,2,0,2,3};
        // The text card has its own alpha texture. Its six vertices occupy
        // the last available quad, excluded from the opaque batch.
        if(t%24==22){
            if(banner64||!officeTitle64)continue;
            banner64=v+picture_count415*6-6;
            for(unsigned j=0;j<6;j++){
                unsigned k=order[j];
                Vec3 p=card->p[k];
                banner64[j]=(vita2d_texture_vertex){p.x,p.y,p.z,
                    ((k==1||k==2)?255.5f:.5f)/256.f,((t>=24?64.f:0.f)+(k<2?63.5f:.5f))/128.f};
            }
            continue;
        }
        for(unsigned j=0;j<6;j++){
            unsigned k=order[j];
            Vec3 p=card->p[k];
            v[used++]=(vita2d_texture_vertex){p.x,p.y,p.z,(u+((k==1||k==2)?127.f:0.f))/1024.f,(y+(k<2?127.f:0.f))/768.f};
        }
    }
    if(used)vita2d_draw_array_textured(pictures415,SCE_GXM_PRIMITIVE_TRIANGLES,v,used,0xffcfcbc5u);
    if(banner64){
        sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
        vita2d_draw_array_textured(officeTitle64,SCE_GXM_PRIMITIVE_TRIANGLES,banner64,6,0xffffffffu);
        sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
    }
}
