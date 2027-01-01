/* Linear GXM mip levels for world textures. The stream and original texels
 * are unchanged. Stop at width eight to keep each mip row naturally aligned. */
enum { MIP_LIMIT018=768u*1024u, MIP_CDRAM018=256u*1024u };
static uint8_t mip_kind018[MAX_TEXTURES];
static uint8_t brick_flag0112[MAX_TEXTURES];
static uint8_t mip_risk018[MAX_TEXTURES];
static uint8_t mip_broad0111[MAX_TEXTURES];
static uint8_t mip_levels018[MAX_TEXTURES];
static uint32_t mip_bytes018[MAX_TEXTURES];

static void mip_observe018(unsigned material,const vita2d_texture_vertex v[3],unsigned source){
    if(mip_kind018[material]!=0)return;
    const float ax=v[1].x-v[0].x,ay=v[1].y-v[0].y,az=v[1].z-v[0].z;
    const float bx=v[2].x-v[0].x,by=v[2].y-v[0].y,bz=v[2].z-v[0].z;
    const float x0=ay*bz-az*by,y0=az*bx-ax*bz,z0=ax*by-ay*bx;
    if(x0*x0+y0*y0+z0*z0>=4096.f*4096.f && mip_broad0111[material]<255)
        ++mip_broad0111[material];
    if(mip_risk018[material]==3)return;
    const float area=(float)(source/2u);
    for(unsigned i=0;i<3;i++){
        const vita2d_texture_vertex *a=v+i,*b=v+((i+1)%3);
        const float x=a->x-b->x,y=a->y-b->y,z=a->z-b->z;
        const float u=a->u-b->u,w=a->v-b->v;
        const float extent=x*x+y*y+z*z;
        const float detail=(u*u+w*w)*area;
        if(extent<1.f || !isfinite(detail))continue;
        const unsigned score=detail>=4.f*extent?3:detail>=extent?2:detail>=.25f*extent?1:0;
        if(score>mip_risk018[material])mip_risk018[material]=(uint8_t)score;
    }
}

static unsigned mip_reserve018(unsigned i,unsigned source,unsigned allowance,unsigned levels){
    unsigned extra=0;
    for(unsigned level=1;level<levels;level++)extra+=source>>(2u*level);
    if(extra>allowance)return 0;
    mip_bytes018[i]=extra;
    mip_levels018[i]=(uint8_t)levels;
    return extra;
}

static unsigned mip_plan018(unsigned count,const uint32_t *source,unsigned free_bytes){
    memset(mip_bytes018,0,sizeof mip_bytes018);
    memset(mip_levels018,0,sizeof mip_levels018);
    const unsigned budget=free_bytes<MIP_LIMIT018?free_bytes:MIP_LIMIT018;
    unsigned used=0;
    /* Only the first 2x2 reduction for foliage. Preserve the alpha-tested
       area using the original cutoff, without collapsing crowns into blobs. */
    for(unsigned i=0;i<count;i++){
        if(mip_kind018[i]==3 || mip_kind018[i]==5)
            used+=mip_reserve018(i,source[i],budget/6-used,2);
    }
    for(unsigned i=0;i<count;i++){
        if(mip_kind018[i]==1)
            used+=mip_reserve018(i,source[i],budget/2-used,source[i]==8192?4:5);
    }
    /* Spend the remaining space on broad high-frequency surfaces first.
       A sub-pixel sliver alone is a poor predictor of visible shimmer. */
    for(int rank=6;rank>=0;rank--){
        for(int large=0;large<2;large++){
            for(unsigned i=0;i<count;i++){
                const int risk=brick_flag0112[i]?6:mip_risk018[i]+(mip_broad0111[i]>0)+(mip_broad0111[i]>=4);
                if(mip_kind018[i]==0 && risk==rank && (source[i]>32768u)==large)
                    used+=mip_reserve018(i,source[i],budget-used,3);
            }
        }
    }
    return used;
}

static uint16_t mip_average565018(const uint16_t texels[4]){
    unsigned r=0,g=0,b=0;
    for(unsigned i=0;i<4;i++){
        unsigned value=texels[i];
        r+=value>>11;
        g+=(value>>5)&63u;
        b+=value&31u;
    }
    return (uint16_t)(((r+2u)/4u<<11)|((g+2u)/4u<<5)|(b+2u)/4u);
}

static uint16_t mip_average4444018(const uint16_t texels[4]){
    unsigned alpha=0,weighted[3]={0},plain[3]={0};
    for(unsigned i=0;i<4;i++){
        unsigned value=texels[i],a=value>>12;
        alpha+=a;
        for(unsigned c=0;c<3;c++){
            unsigned channel=(value>>(4u*c))&15u;
            weighted[c]+=channel*a;
            plain[c]+=channel;
        }
    }
    unsigned result=(alpha+2u)/4u<<12;
    for(unsigned c=0;c<3;c++){
        /* Carry the existing RGB bleed even when all four texels have zero alpha. */
        unsigned channel=alpha?(weighted[c]+alpha/2u)/alpha:(plain[c]+2u)/4u;
        result|=channel<<(4u*c);
    }
    return (uint16_t)result;
}

static void mip_downsample018(uint16_t *out,const uint16_t *src,unsigned side,int alpha){
    for(unsigned y=0;y<side/2;y++){
        const uint16_t *row=src+2u*y*side;
        for(unsigned x=0;x<side;x+=2){
            const uint16_t four[4]={row[x],row[x+1],row[x+side],row[x+side+1]};
            *out++=alpha?mip_average4444018(four):mip_average565018(four);
        }
    }
}

/* Adjust only existing alpha-tested materials. Keep the 0.5 shader cutoff
 * and choose the coverage closest to the unfiltered base. Blended materials
 * keep the average alpha from the source texels. */
static void mip_coverage018(uint16_t *texels,unsigned count,unsigned target){
    unsigned bins[16]={0};
    for(unsigned i=0;i<count;i++)++bins[texels[i]>>12];
    unsigned present=0;
    for(unsigned i=8;i<16;i++)present+=bins[i];
    unsigned cutoff=8,best=present>target?present-target:target-present;
    for(unsigned i=15,total=0;i>0;i--){
        total+=bins[i];
        unsigned error=total>target?total-target:target-total;
        if(error<best){best=error;cutoff=i;}
    }
    if(cutoff==8)return;
    for(unsigned i=0;i<count;i++){
        const unsigned input=texels[i]>>12;
        unsigned output=input<cutoff ? 8u*input/cutoff :
            cutoff==15 ? 15u : 8u+7u*(input-cutoff)/(15u-cutoff);
        texels[i]=(uint16_t)((texels[i]&4095u)|(output<<12));
    }
}

static int mip_install018(SceGxmTexture *texture,uint16_t *pixels,unsigned side,unsigned levels,int alpha,int cutout){
    if(sceGxmTextureGetType(texture)!=SCE_GXM_TEXTURE_LINEAR || sceGxmTextureGetData(texture)!=pixels ||
       sceGxmTextureGetWidth(texture)!=side || sceGxmTextureGetHeight(texture)!=side ||
       sceGxmTextureGetFormat(texture)!=(alpha?SCE_GXM_TEXTURE_FORMAT_A4R4G4B4:SCE_GXM_TEXTURE_FORMAT_R5G6B5))return 0;
    SceGxmTexture filtered=*texture;
    if(sceGxmTextureSetMipmapCount(&filtered,levels)<0 ||
       sceGxmTextureSetMipFilter(&filtered,SCE_GXM_TEXTURE_MIP_FILTER_ENABLED)<0 ||
       sceGxmTextureSetMinFilter(&filtered,SCE_GXM_TEXTURE_FILTER_LINEAR)<0)return 0;
    const unsigned area=side*side;
    uint16_t *src=pixels;
    for(unsigned level=1;level<levels;level++){
        uint16_t *out=src+side*side;
        mip_downsample018(out,src,side,alpha);
        src=out;
        side/=2;
    }
    if(cutout){
        unsigned covered=0;
        for(unsigned i=0;i<area;i++)covered+=(pixels[i]>>12)>=8;
        src=pixels+area;
        /* Coverage changes are independent of any previous level adjustment. */
        for(unsigned level=1;level<levels;level++){
            unsigned divisor=1u<<(2u*level),count=area/divisor;
            mip_coverage018(src,count,(covered+divisor/2)/divisor);
            src+=count;
        }
    }
    *texture=filtered;
    return 1;
}
