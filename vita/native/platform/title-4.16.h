/* The level owns active textures. Release only after the GPU wait at level exit. */
static vita2d_texture *title_tex30[3];
static int title_tried30[3];
static vita2d_texture *intro_logos48[10];
static void load_intro48(void){
    FILE *f=fopen("ux0:data/postal2-vita/visual48.bin","rb");
    if(!f)return;
    char tag[8];
    if(fread(tag,1,8,f)==8&&!memcmp(tag,"P2ART048",8)&&
       !fseek(f,0,SEEK_END)&&ftell(f)==3276808L&&!fseek(f,655368L,SEEK_SET)){
        for(int i=0;i<10;i++){
            vita2d_texture *t=vita2d_create_empty_texture(i?512:256,i?128:256);
            if(!t)break;
            if(fread(vita2d_texture_get_datap(t),4,65536,f)!=65536){vita2d_free_texture(t);break;}
            vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
            intro_logos48[i]=t;
        }
    }
    fclose(f);
}
static void free_title30(void){
    for(int i=0;i<10;i++){
        if(intro_logos48[i])vita2d_free_texture(intro_logos48[i]);
        intro_logos48[i]=NULL;
    }
    fx30.intro_logo=0;fx30.titles[3][3]=0;
    for(int i=0;i<3;i++){
        if(title_tex30[i])vita2d_free_texture(title_tex30[i]);
        title_tex30[i]=NULL;title_tried30[i]=0;fx30.titles[i][3]=0.f;
    }
}
static void draw_title30(void){
    unsigned id=fx30.intro_logo;
    if(id>=1 && id<=10 && intro_logos48[id-1]){
        const float *p=fx30.titles[3];
        if(p[3]>0.f && p[3]<=1.f && p[2]>0.f && p[2]<=4.f){
            uint32_t alpha=(uint32_t)((fx30.tints[3]>>24)*p[3]+.5f);
            float width=960.f*p[2],height=id==1?width:width*.25f;
            float scale=width/(id==1?256.f:512.f);
            if(alpha)vita2d_draw_texture_tint_scale(intro_logos48[id-1],960.f*p[0]-width*.5f,544.f*p[1]-height*.5f,
                scale,scale,(fx30.tints[3]&0x00ffffff)|(alpha<<24));
        }
    }
    for(int i=0;i<3;i++){
        const float *p=fx30.titles[i];
        if(!(p[3]>0.f && p[3]<=1.f && p[2]>0.f && p[2]<=4.f))continue;
        uint32_t alpha=(uint32_t)((fx30.tints[i]>>24)*p[3]+.5f);
        if(!alpha)continue;
        const int tw=i==0?1024:512;
        if(!title_tried30[i]){
            title_tried30[i]=1;
            FILE *f=fopen("ux0:data/postal2-vita/title30.bin","rb");
            if(!f)continue;
            char h[8];
            const long offset=8L+(i==0?0L:i==1?1048576L:1572864L);
            if(fread(h,1,8,f)==8&&!memcmp(h,"P2T3LY30",8)&&
               !fseek(f,0,SEEK_END)&&ftell(f)==2097160L&&!fseek(f,offset,SEEK_SET)){
                vita2d_texture *t=vita2d_create_empty_texture(tw,256);
                if(t){
                    if(fread(vita2d_texture_get_datap(t),4,tw*256,f)==(size_t)tw*256){
                        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
                        title_tex30[i]=t;
                    }else vita2d_free_texture(t);
                }
            }
            fclose(f);
        }
        if(!title_tex30[i])continue;
        float width=960.f*p[2],height=width*256.f/tw;
        vita2d_draw_texture_tint_scale(title_tex30[i],960.f*p[0]-width*.5f,544.f*p[1]-height*.5f,
            width/tw,height/256.f,(fx30.tints[i]&0x00ffffff)|(alpha<<24));
    }
}
