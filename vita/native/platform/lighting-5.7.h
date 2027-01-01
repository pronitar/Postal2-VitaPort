/* Map loading and rendering run on the game thread. No per-frame searches. */
typedef struct {Vec3 center;float radius;float rgb[3];} Lamp57;
_Static_assert(sizeof(Lamp57)==7*sizeof(float),"light ABI");
static Lamp57 lamps57[1024];
static unsigned lamp_n57,illum57[MAX_BATCHES];
static int sky_present57,sky_rotation57;
void map_lights57(const float *data,unsigned count,int sky,int yaw){
    if(job61>=0&&sceKernelGetThreadId()==job61){
        count61=count>1024?1024:count;
        if(count61)memcpy(lights61,data,count61*7*sizeof(float));
        sky61=sky;yaw61=yaw;return;
    }
    lamp_n57=count>1024?1024:count;
    if(lamp_n57)memcpy(lamps57,data,sizeof *lamps57*lamp_n57);
    sky_present57=sky;sky_rotation57=yaw;
}
static uint32_t bins77[2][64][32];
static uint16_t affected77[65536];
static unsigned ends77[MAX_BATCHES],used77,limit77;
static int cell77(float x){
    if(!(x>-16384.f))return 0;
    if(x>=16384.f)return 63;
    return (int)floorf(x/512.f)+32;
}
static unsigned rgb77(float sum[3]){
    unsigned shade=0;
    for(unsigned k=0;k<3;k++)shade|=(unsigned)(fminf(sum[k],1.f)*7.f+.5f)<<(k*3);
    return shade;
}
static void prepare_lights57(const Cover42 *cover){
    uint64_t start=sceKernelGetProcessTimeWide();
    unsigned tested=0,total=0;
    used77=0;limit77=ng;
    memset(bins77,0,sizeof bins77);
    unsigned words=(lamp_n57+31u)/32u;
    for(unsigned j=0;j<lamp_n57;j++){
        Lamp57 *l=lamps57+j;
        for(unsigned a=0;a<2;a++){
            float v=a?l->center.y:l->center.x;
            int hi=cell77(v+l->radius);
            for(int lo=cell77(v-l->radius);lo<=hi;lo++)bins77[a][lo][j>>5]|=1u<<(j&31u);
        }
    }
    for(unsigned i=0;i<ng;i++){
        const Batch *b=groups+i;
        ends77[i]=used77;
        if(illum57[i]&0x8000u)continue;
        illum57[i]=0;
        if(!lamp_n57||b->mat>=1024||leaf_mask24[b->mat])continue;
        total+=lamp_n57;
        float sum[3]={0};
        unsigned x=cell77(b->mid.x),y=cell77(b->mid.y);
        int roof=-1;
        for(unsigned w=0;w<words;w++){
            unsigned bits=bins77[0][x][w]&bins77[1][y][w];
            while(bits){
                unsigned j=(w<<5)+__builtin_ctz(bits);
                bits&=bits-1;tested++;
                const Lamp57 *light=lamps57+j;
                Vec3 d=subtract(light->center,b->mid);
                float r=light->radius;
                if(fabsf(d.x)>r||fabsf(d.y)>r||fabsf(d.z)>r)continue;
                float dist=dot(d,d);
                if(dist>=r*r)continue;
                if(cover&&!cover->overflow&&d.z>128.f){
                    if(roof<0)roof=overhead42(cover,b->mid.x,b->mid.y,b->mid.z);
                    if(roof&&!overhead42(cover,light->center.x,light->center.y,light->center.z))continue;
                }
                float f=1.f-sqrtf(dist)/r;
                for(unsigned k=0;k<3;k++)sum[k]+=f*f*light->rgb[k];
                if(used77<65536)affected77[used77++]=(uint16_t)j;
                else if(limit77==ng)limit77=i; // Truncated rows keep the full original estimate.
            }
        }
        ends77[i]=used77;
        illum57[i]=rgb77(sum);
    }
    char msg[128];
    snprintf(msg,sizeof msg,"GRID77 tested=%u all=%u pairs=%u clipped=%u us=%u",tested,total,used77,ng-limit77,(unsigned)(sceKernelGetProcessTimeWide()-start));
    runtime_console_line(msg);
}
const float *lamp_data77(unsigned *n){*n=lamp_n57;return (const float *)lamps57;}
typedef unsigned (*Zone77)(const void *,float,float,float);
void restrict_lamps77(const uint64_t *m,unsigned n,const void *game,Zone77 zone){
    if(n!=lamp_n57||!game||!m||!zone)return;
    unsigned skipped=0,changed=0,begin=0;
    for(unsigned i=0;i<limit77;begin=ends77[i],i++){
        if(ends77[i]==begin||!illum57[i]||(illum57[i]&0x8000u))continue;
        const Batch *b=groups+i;
        Vec3 c=b->mid,h=b->half;
        if(h.x>256.f||h.y>256.f||h.z>256.f)continue;
        unsigned z=zone(game,c.x,c.y,c.z);
        if(!z||z>=64)continue;
        uint64_t bit=UINT64_C(1)<<z;
        unsigned p=begin;
        while(p<ends77[i]&&(m[affected77[p]]&bit))p++;
        if(p==ends77[i])continue;
        // Ambiguous batches crossing a doorway keep all contributions.
        if(zone(game,c.x-h.x,c.y-h.y,c.z-h.z)!=z||zone(game,c.x+h.x,c.y+h.y,c.z+h.z)!=z)continue;
        float sum[3]={0};
        for(p=begin;p<ends77[i];p++){
            unsigned j=affected77[p];
            if(!(m[j]&bit)){skipped++;continue;}
            const Lamp57 *l=lamps57+j;
            Vec3 d=subtract(l->center,c);
            float f=1.f-sqrtf(dot(d,d))/l->radius;
            for(unsigned k=0;k<3;k++)sum[k]+=f*f*l->rgb[k];
        }
        unsigned shade=rgb77(sum);
        changed+=shade!=illum57[i];illum57[i]=shade;
    }
    char msg[96];snprintf(msg,sizeof msg,"LIGHT77 blocked=%u groups=%u",skipped,changed);runtime_console_line(msg);
}
// Combine the compressed bake with the zone's diffuse response. The
// previous replacement discarded the entire room/sky term when even a
// single lumel was valid. Quadratic falloff preserves highlights and makes
// the transition continuous across the last quantization step.
static inline unsigned diffuse76(unsigned tone,unsigned ambient){
    unsigned t=tone<4?4:tone;
    unsigned dark=28u-t;
    unsigned indirect=(ambient*dark*dark+784u)/1568u;
    return (t*255u+14u)/28u+indirect;
}
static unsigned tint_source77(unsigned color,unsigned light){
    if((light&0xe000u)==0xa000u || (light&0xc000u)==0xc000u){
        static const unsigned tone[8]={0,5,21,47,83,130,187,255};
        return (color&0xff000000u) | tone[light&7u] | (tone[(light>>3)&7u]<<8) | (tone[(light>>6)&7u]<<16);
    }
    if(light&0x8000u){
        unsigned rgb=color&0xff000000u;
        for(unsigned k=0;k<3;k++){
            unsigned l=(light>>(3*k))&7u;
            unsigned tone=4*l;
            unsigned ambient=(color>>(8*k))&255u;
            rgb|=diffuse76(tone,ambient)<<(8*k);
        }
        return rgb;
    }
    if(!light)return color;
    unsigned out=color&0xff000000;
    float peak=fmaxf(light&7,fmaxf((light>>3)&7,(light>>6)&7));
    for(unsigned k=0;k<3;k++){
        unsigned c=(color>>(8*k))&255,amount=(light>>(k*3))&7;
        float v=c+(255-c)*(amount/7.f)-c*(peak-amount)/14.f;
        out|=(unsigned)fminf(255.f,fmaxf(v,0.f))<<(8*k);
    }
    return out;
}

// Sample nearby authored world lighting once when W22 is created.
// tint_source77 already returns the decoded RGB used by the renderer.
static unsigned glass_light020(Vec3 point){
    float weight=0.f,rgb[3]={0};
    for(unsigned i=0;i<ng;i++){
        const Batch *batch=groups+i;
        if(batch->first>=horizon_bsp412||(illum57[i]&0xc000u)!=0xc000u||leaf_mask24[batch->mat])continue;
        Vec3 d=subtract(point,batch->mid);
        float distance=dot(d,d);
        if(distance>256.f*256.f)continue;
        float local=4096.f/(4096.f+distance);
        local*=local;
        unsigned tint=tint_source77(0xff000000u,illum57[i]);
        for(unsigned channel=0;channel<3;channel++)rgb[channel]+=local*((tint>>(8*channel))&255u);
        weight+=local;
    }
    if(weight<=0.f)return 0xffffffffu;
    unsigned tint=0xff000000u;
    for(unsigned channel=0;channel<3;channel++){
        unsigned c=(unsigned)(fminf(255.f,rgb[channel]/weight)+.5f);
        tint|=c<<(8*channel);
    }
    return tint;
}

/* Join only shared, coplanar BSP edges of a single material. Never merge
   through corners, across floors, or into the terrain/static mesh stream. */
typedef struct {unsigned face;uint16_t group;uint8_t edge,valid;} Edge61;
typedef struct {unsigned parent,n,r,g,b;} Sum61;
static unsigned root61(Sum61 *s,unsigned a){
    while(s[a].parent!=a){s[a].parent=s[s[a].parent].parent;a=s[a].parent;}
    return a;
}
static Vec3 point61(const vita2d_texture_vertex *v){return (Vec3){v->x,v->y,v->z};}
static unsigned hash61(Vec3 p){
    return (unsigned)(int)roundf(p.x*8)*73856093u ^ (unsigned)(int)roundf(p.y*8)*19349663u ^ (unsigned)(int)roundf(p.z*8)*83492791u;
}
static int same61(Vec3 a,Vec3 b){
    Vec3 d=subtract(a,b);return dot(d,d)<.01f;
}
static Vec3 normal61(const vita2d_texture_vertex *v){
    Vec3 a=point61(v),u=subtract(point61(v+1),a),w=subtract(point61(v+2),a);
    return (Vec3){u.y*w.z-u.z*w.y,u.z*w.x-u.x*w.z,u.x*w.y-u.y*w.x};
}
static void planar61(unsigned solid){
    if(!ng||ng>65535)return;
    Sum61 *s=calloc(ng,sizeof *s);
    Edge61 *table=calloc(65536,sizeof *table);
    if(!s||!table){free(s);free(table);return;}
    unsigned joined=0;
    for(unsigned i=0;i<ng;i++){
        const Batch *b=groups+i;
        s[i].parent=i;
        if((illum57[i]&0xfe00u)!=0x8000u||b->first>=solid)continue;
        for(unsigned j=b->first;j<b->first+b->n&&j<solid;j++){
            const vita2d_texture_vertex *v=face600(j);
            Vec3 norm=normal61(v);float length=dot(norm,norm);
            if(!(length>.01f))continue;
            for(unsigned k=0;k<3;k++){
                Vec3 x=point61(v+k),y=point61(v+(k+1)%3);
                unsigned h=hash61(x)^hash61(y)^(b->mat*2654435761u);
                h^=h>>16;
                for(unsigned attempt=0;attempt<6;attempt++){
                    Edge61 *e=&table[(h+attempt)&65535u];
                    if(!e->valid){*e=(Edge61){j,i,k,1};break;}
                    if(groups[e->group].mat!=b->mat)continue;
                    const vita2d_texture_vertex *f=face600(e->face);
                    Vec3 a=point61(f+e->edge),c=point61(f+(e->edge+1)%3);
                    if(!((same61(x,a)&&same61(y,c))||(same61(x,c)&&same61(y,a))))continue;
                    if(e->group==i)break;
                    Vec3 other=normal61(f);
                    float d=dot(norm,other);
                    if(d*d>.99996f*length*dot(other,other)){
                        unsigned l=root61(s,i),r=root61(s,e->group);
                        if(l!=r){s[l].parent=r;joined++;}
                    }
                    break;
                }
            }
        }
    }
    for(unsigned i=0;i<ng;i++)if((illum57[i]&0xfe00u)==0x8000u){
        Sum61 *v=s+root61(s,i);
        unsigned w=groups[i].n,a=illum57[i];
        v->n+=w;v->r+=w*(a&7);v->g+=w*((a>>3)&7);v->b+=w*((a>>6)&7);
    }
    for(unsigned i=0;i<ng;i++)if((illum57[i]&0xfe00u)==0x8000u){
        Sum61 *v=s+root61(s,i);unsigned n=v->n;
        if(!n)continue;
        unsigned r=(v->r+n/2)/n,g=(v->g+n/2)/n,b=(v->b+n/2)/n;
        illum57[i]=0x8000u|r|(g<<3)|(b<<6);
    }
    free(table);free(s);
    char note[80];snprintf(note,sizeof note,"LIGHT61 shared_edges=%u groups=%u",joined,ng);
    runtime_console_line(note);
}





// Both inputs form the key. Dynamic flashes are applied after this lookup.
static inline unsigned tint_lamps57(unsigned color,unsigned light){
    static struct {unsigned color,light,result;} memo[1024];
    if(!light)return color;
    unsigned i=((color^(light*0x9e3779b9u)) * 0x85ebca6bu)>>22;
    if(memo[i].color!=color||memo[i].light!=light){
        memo[i].color=color;memo[i].light=light;
        memo[i].result=tint_source77(color,light);
    }
    return memo[i].result;
}
