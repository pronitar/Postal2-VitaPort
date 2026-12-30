/* Seven opaque architectural materials. Never resample masks, signs, UI,
   or the source cache itself. Reuse the pre-existing conversion scratch. */
static const uint8_t shop_materials416[]={14,20,27,37,49,52,89};
static int compact416(unsigned mat){
    for(unsigned i=0;i<sizeof shop_materials416;i++)if(mat==shop_materials416[i])return 1;
    return 0;
}
static void half565_416(uint16_t *out,const uint16_t *in){
    for(unsigned y=0;y<256;y+=2)for(unsigned x=0;x<256;x+=2){
        const uint16_t *p=in+y*256+x;
        unsigned a=p[0],b=p[1],c=p[256],d=p[257];
        unsigned r=(a>>11)+(b>>11)+(c>>11)+(d>>11);
        unsigned g=(a&2016)+(b&2016)+(c&2016)+(d&2016);
        unsigned l=(a&31)+(b&31)+(c&31)+(d&31);
        *out++=(uint16_t)((((r+2)>>2)<<11)|(((g+64)>>2)&2016)|((l+2)>>2));
    }
}
