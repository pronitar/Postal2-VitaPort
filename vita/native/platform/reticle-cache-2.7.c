// One immutable 32x32 texture per style for the lifetime of the UI.
// A failed allocation selects the rectangle fallback without repeated retries.
static vita2d_texture *reticle27_cache[3];
static unsigned char reticle27_tried[3];
static void cached_reticle27(int style,int alpha){
    if(style<1 || style>3 || alpha<=0)return;
    if(alpha>100)alpha=100;
    int index=style-1;
    if(!reticle27_tried[index]){
        reticle27_tried[index]=1;
        vita2d_texture *tex=vita2d_create_empty_texture(32,32);
        if(tex){
            uint32_t *pixels=vita2d_texture_get_datap(tex);
            unsigned stride=vita2d_texture_get_stride(tex)/4;
            if(!pixels || stride<32){
                vita2d_free_texture(tex);
            }else{
                const ReticleRect27 *rects=style==1?reticle27_1:style==2?reticle27_2:reticle27_3;
                unsigned count=(style==1?sizeof reticle27_1:style==2?sizeof reticle27_2:sizeof reticle27_3)/sizeof *rects;
                for(int y=0;y<32;y++)
                    for(int x=0;x<32;x++)pixels[y*stride+x]=0;
                for(unsigned i=0;i<count;i++){
                    ReticleRect27 r=rects[i];
                    uint32_t color=r.tone==2?0xffffffffu:0xff101010u;
                    for(int y=16+r.y;y<16+r.y+r.h;y++)
                        for(int x=16+r.x;x<16+r.x+r.w;x++)pixels[y*stride+x]=color;
                }
                vita2d_texture_set_filters(tex,SCE_GXM_TEXTURE_FILTER_POINT,SCE_GXM_TEXTURE_FILTER_POINT);
                reticle27_cache[index]=tex;
            }
        }
    }
    if(!reticle27_cache[index]){
        reticle27(style,alpha);
        return;
    }
    uint32_t opacity=((uint32_t)(alpha*255+50)/100u)<<24;
    vita2d_draw_texture_tint(reticle27_cache[index],464,256,opacity|0x00ffffffu);
}
