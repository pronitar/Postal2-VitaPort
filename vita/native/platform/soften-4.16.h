/* CPU preprocessing once per map. A single 4:1:1:1:1 cutout / 12:1:1:1:1 colour pass, no extra GPU surfaces.
   The 4-bit cutouts already have padded edge colours in the source cache. */
static inline unsigned soft_channel34(unsigned c,unsigned a,unsigned b,unsigned d,unsigned e,unsigned mask,unsigned shift){
    return (((1u<<shift)-4)*(c&mask)+(a&mask)+(b&mask)+(d&mask)+(e&mask)+(1u<<(shift-1)))>>shift;
}
static inline int luma34(unsigned p){
    return (int)(((p>>11)*2+((p>>5)&63)*2+(p&31)*2));
}
static int detailed34(const uint16_t *src,unsigned n){
    // Sample both axes. Skip uniformly painted walls, smooth lighting and sky.
    int energy=0,rough=0;
    for(unsigned y=3;y<n;y+=n/8)for(unsigned x=5;x<n;x+=n/8){
        unsigned i=y*n+x;
        int v=luma34(src[i]),a=abs(v-luma34(src[i+1])),b=abs(v-luma34(src[i+n]));
        energy+=a+b;rough+=(a+b>48);
    }
    return energy>=2150 && rough>=13;
}
static int soften34(uint16_t *dst,uint16_t *scratch,unsigned n,int masked){
    if(n!=128 && n!=256)return 0;
    if(!masked && !detailed34(dst,n))return 0;
    memcpy(scratch,dst,2*n*n);
    if(masked){
        // Avoid softening single-pixel wires and sparsely covered fencing.
        unsigned opaque=0,edges=0;
        for(unsigned y=1;y<n;y+=n/16)for(unsigned x=1;x<n;x+=n/16){
            unsigned i=y*n+x;
            opaque+=scratch[i]>>12;
            edges+=abs((scratch[i]>>12)-(scratch[i+1]>>12))+abs((scratch[i]>>12)-(scratch[i+n]>>12));
        }
        if(opaque<960 || opaque>2880 || edges<540)return 0;
    }
    for(unsigned y=0;y<n;y++){
        unsigned row=y*n,lo=y?row-n:row,hi=y+1<n?row+n:row;
        for(unsigned x=0;x<n;x++){
            unsigned i=row+x,c=scratch[i],a=scratch[x?i-1:i],b=scratch[x+1<n?i+1:i],d=scratch[lo+x],e=scratch[hi+x];
#define CH34(k,m) (soft_channel34(c>>(k),a>>(k),b>>(k),d>>(k),e>>(k),m,masked?3:4)<<(k))
            dst[i]=masked?(CH34(0,15)|CH34(4,15)|CH34(8,15)|CH34(12,15)):(CH34(0,31)|CH34(5,63)|CH34(11,31));
#undef CH34
        }
    }
    return 1;
}

