/* Clip level triangles in tangent coordinates. Each retained point keeps its
   actual world height, including either side of a step. */
typedef struct { Vec3 p; float s,t,h; } Clip421;
typedef struct { FxEmitter30 key; unsigned n; vita2d_texture_vertex v[192]; } Floor421;
static Floor421 floors421[16];
static unsigned cursor421,locked421;
static char floor_map421[sizeof map_name];
static float edge421(Clip421 p,unsigned side){
    float d=side<2?p.s:side<4?p.t:p.h;
    return 1.f+(side&1?-d:d);
}
static unsigned cut421(Clip421 *out,const Clip421 *in,unsigned n,unsigned edge){
    unsigned k=0;
    Clip421 a=in[n-1];
    float da=edge421(a,edge);
    for(unsigned i=0;i<n;i++){
        Clip421 b=in[i];
        float db=edge421(b,edge);
        if((da<0 && db>0)||(da>0 && db<0)){
            float u=da/(da-db);
            out[k++]=(Clip421){add414(a.p,subtract(b.p,a.p),u),
                 a.s+u*(b.s-a.s),a.t+u*(b.t-a.t),a.h+u*(b.h-a.h)};
        }
        if(db>=0)out[k++]=b;
        a=b;da=db;
    }
    return k;
}
static void project421(Floor421 *cache,FxEmitter30 e){
    Vec3 z=e.hit;
    if(!(z.z>=.55f&&fabsf(dot(z,z)-1.f)<.002f))z=(Vec3){0,0,1};
    float k=1.f/(1.f+z.z);
    Vec3 x={1-z.x*z.x*k,-z.x*z.y*k,-z.x},y={x.y,1-z.y*z.y*k,-z.y};
    Vec3 reach={e.h*(fabsf(x.x)+fabsf(y.x))+16.f*fabsf(z.x),e.h*(fabsf(x.y)+fabsf(y.y))+16.f*fabsf(z.y),e.h*(fabsf(x.z)+fabsf(y.z))+16.f*fabsf(z.z)}; unsigned scanned=0,tested=0,total=0;
    cache->key=e;cache->n=0;
    for(unsigned i=0;i<ng;i++){
        Batch b=groups[i];
        Vec3 d=subtract(b.mid,e.pos);
        if(fabsf(d.x)>reach.x+b.half.x||fabsf(d.y)>reach.y+b.half.y||fabsf(d.z)>reach.z+b.half.z)continue;
        for(unsigned j=0;j<b.n;j++){
            if(++scanned>3072)return;
            const vita2d_texture_vertex *v=face600(b.first+j);
            if((v[0].x<e.pos.x-reach.x&&v[1].x<e.pos.x-reach.x&&v[2].x<e.pos.x-reach.x)||
               (v[0].x>e.pos.x+reach.x&&v[1].x>e.pos.x+reach.x&&v[2].x>e.pos.x+reach.x)||
               (v[0].y<e.pos.y-reach.y&&v[1].y<e.pos.y-reach.y&&v[2].y<e.pos.y-reach.y)||
               (v[0].y>e.pos.y+reach.y&&v[1].y>e.pos.y+reach.y&&v[2].y>e.pos.y+reach.y)||
               (v[0].z<e.pos.z-reach.z&&v[1].z<e.pos.z-reach.z&&v[2].z<e.pos.z-reach.z)||
               (v[0].z>e.pos.z+reach.z&&v[1].z>e.pos.z+reach.z&&v[2].z>e.pos.z+reach.z))continue;
            if(++tested>1536)return;
            Clip421 a[12],tmp[12];
            for(unsigned l=0;l<3;l++){
                Vec3 p={v[l].x,v[l].y,v[l].z},q=subtract(p,e.pos);
                a[l]=(Clip421){p,dot(q,x)/e.h,dot(q,y)/e.h,dot(q,z)/3.f};
            }
            Vec3 u=subtract(a[1].p,a[0].p),w=subtract(a[2].p,a[0].p);
            Vec3 normal={u.y*w.z-u.z*w.y,u.z*w.x-u.x*w.z,u.x*w.y-u.y*w.x};
            float facing=dot(normal,z);
            if(!(normal.z*normal.z>.3025f*dot(normal,normal))||facing*facing<.88f*dot(normal,normal))continue;
            unsigned n=3;
            for(unsigned l=0;l<6&&n>=3;l++)
                n=l&1?cut421(a,tmp,n,l):cut421(tmp,a,n,l);
            for(unsigned l=2;l<n;l++){
                Clip421 t[]={a[0],a[l-1],a[l]};
                if(total+3>192)return;
                for(unsigned m=0;m<3;m++){
                    Clip421 p=t[m];
                    float s=(64.f+63.5f*clamp(p.s,-1,1))/256.f;
                    float r=(64.f+63.5f*clamp(p.t,-1,1))/256.f;
                    cache->v[total++]=(vita2d_texture_vertex){p.p.x+z.x*.4f,p.p.y+z.y*.4f,p.p.z+z.z*.4f,s,r};
                }
            }
        }
    }
    cache->n=total;
}
static Floor421 *floor421(FxEmitter30 e,unsigned *budget){
    Floor421 *slot=NULL;
    if(strncmp(floor_map421,map_name,sizeof floor_map421)){
        reset_floor421();
        memcpy(floor_map421,map_name,sizeof floor_map421);
    }
    for(unsigned i=0;i<16;i++){
        FxEmitter30 key=floors421[i].key;
        if(key.flags&&key.id==e.id){
            Vec3 shift=subtract(key.pos,e.pos),tilt=subtract(key.hit,e.hit);
            if(key.flags==e.flags&&dot(shift,shift)<.09f&&dot(tilt,tilt)<.0001f&&fabsf(key.h-e.h)<.25f){locked421|=1u<<i;return floors421+i;}
            if(locked421&(1u<<i))return NULL;
            slot=floors421+i;break;
        }
    }
    if(!*budget)return NULL;
    --*budget;
    if(!slot){
        if(locked421==65535)return NULL;
        do{slot=floors421+(cursor421++%16);}while(locked421&(1u<<(slot-floors421)));
    }
    locked421|=1u<<(slot-floors421);
    project421(slot,e);
    return slot;
}
