#ifndef P2_FIRE_LIGHT419
#define P2_FIRE_LIGHT419
/* Read the player's preloaded front22 flame field only while the menu owns
   the source. Store normalized luminance for animation, no GPU references.
   4 KiB, no extra disk reads and no texture allocations in gameplay. */
static uint8_t fire_field419[64*64];
static int fire_field_ready419;
static void fire_light_init419(const void *rgba){
    if(fire_field_ready419||!rgba)return;
    const uint8_t *p=(const uint8_t *)rgba;
    unsigned sum=0;
    for(unsigned y=0;y<64;y++)for(unsigned x=0;x<64;x++){
        unsigned a=0;
        for(unsigned j=1;j<8;j+=2)for(unsigned i=1;i<8;i+=2)
            a+=p[4u*((8*y+j)*512u+8*x+i)];
        unsigned shade=(a+8u)>>4;
        fire_field419[y*64+x]=(uint8_t)shade;
        sum+=shade;
    }
    if(sum>0){
        int mid=(int)((sum+2048u)>>12);
        for(unsigned i=0;i<4096;i++){
            int v=128+2*((int)fire_field419[i]-mid);
            fire_field419[i]=(uint8_t)(v<0?0:v>255?255:v);
        }
        fire_field_ready419=1;
    }
}
/* Drift in texture space. The full phase is 4.194304 s, including the
   interpolation between the last and first scanlines. */
static inline float fire_light419(unsigned seed,uint64_t us){
    if(!fire_field_ready419)return 1.f;
    unsigned phase=(unsigned)us;
    unsigned x=(seed*37u)&63u,y=((phase>>16)+(seed>>2))&63u;
    float t=(float)(phase&65535u)*(1.f/65536.f);
    float a=fire_field419[(y<<6)+x],b=fire_field419[(((y+1u)&63u)<<6)+x];
    return 1.f+(a+(b-a)*t-128.f)*(.30f/128.f);
}
static inline unsigned fire_alpha419(float base,unsigned seed,uint64_t us){
    float a=base*fire_light419(seed,us);
    return (unsigned)(a>255.f?255.f:a<0.f?0.f:a);
}
#endif
