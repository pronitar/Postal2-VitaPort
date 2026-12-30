// The PC converter supplies one packed sheet and one RGB565 sky for the opening maps.
static vita2d_texture *reticles48,*reticle_mask419,*sky48;
static int reticle_mask_style419;
static unsigned char reticle_count57;
static void load_art48(void){
    if(reticles48)return;
    Stream53c *f=ui500_open(root500(),11,0);
    if(!f)return;
    vita2d_texture *sheet=vita2d_create_empty_texture(512,256);
    if(sheet&&ui500_read(vita2d_texture_get_datap(sheet),4,512*256,f)==512*256&&
        ui500_read(&reticle_count57,1,1,f)==1&&reticle_count57>=9&&reticle_count57<=17){
        reticles48=sheet;
        vita2d_texture_set_filters(sheet,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        reticle_mask419=vita2d_create_empty_texture(32,32);
        if(reticle_mask419)vita2d_texture_set_filters(reticle_mask419,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    }else if(sheet)vita2d_free_texture(sheet);
    ui500_close(f);
}
static const char *reticle_name48(int style){
    static const char labels[][2][48]={
        {"Открытое большое","Large open"}, {"Красная точка","Red dot"}, {"Крест","Cross"},
        {"Открытое","Open"}, {"Белые линии","White lines"}, {"Круг","Circle"},
        {"Красные линии","Red lines"}, {"Зелёная точка","Green dot"}, {"Четыре точки","Four dots"}
    };
    static char name[24];
    if(!reticles48)return style==2?L27("Точка","Dot"):style==3?L27("Крест","Cross"):L27("Стандартное","Standard");
    if(style>=1&&style<=9)return labels[style-1][!!english27];
    snprintf(name,sizeof name,"xPatch %02d",style-9);
    return name;
}
static void draw_reticle48(int style,int alpha,float y){
    if(!reticles48||style<1||style>17||alpha<=0)return;
    if(style>reticle_count57)style=1;
    const int index=style-1;
    if(reticle_mask419 && reticle_mask_style419!=style){
        vita2d_wait_rendering_done();
        uint32_t *mask=vita2d_texture_get_datap(reticle_mask419);
        const uint32_t *source=vita2d_texture_get_datap(reticles48);
        int ox=(index%8)*64,oy=(index/8)*64;
        for(int y=0;y<32;y++)for(int x=0;x<32;x++){
            unsigned a=0;
            for(int dy=-1;dy<=2;dy++)for(int dx=-1;dx<=2;dx++){
                int px=x*2+dx,py=y*2+dy;
                if(px>=0&&px<64&&py>=0&&py<64){unsigned v=source[(oy+py)*512+ox+px]>>24;if(v>a)a=v;}
            }
            mask[y*32+x]=(a<<24)|0x00ffffffu;
        }
        reticle_mask_style419=style;
    }
    const float size=style==2||style==9?96.f:style==1?32.f:style==4||style==8?64.f:32.f;
    float scale=size/64.f;
    uint32_t color=0xffffffu|((unsigned)((alpha*255+50)/100)<<24);
    /* A single dark contour preserves the original colored reticle. */
    if(reticle_mask419){
        uint32_t halo=((unsigned)((alpha*190+50)/100)<<24);
        vita2d_draw_texture_tint_part_scale(reticle_mask419,480-size*.5f,y-size*.5f,
            0,0,32,32,size/32.f,size/32.f,halo);
    }
    vita2d_draw_texture_tint_part_scale(reticles48,480-size*.5f,y-size*.5f,
        (index%8)*64,(index/8)*64,64,64,scale,scale,color);
}
