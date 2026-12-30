/* Masked surfaces are drawn without depth writes. Compare parallel sheets at
 * the same point in their plane so that a narrow strip at one side cannot
 * overpaint a nearer sheet when the camera is oblique. Positions, indices,
 * texture coordinates and alpha stay intact. Runs may cross batch boundaries. */
static Vec3 point56(const vita2d_texture_vertex *p){return (Vec3){p->x,p->y,p->z};}
static Vec3 normal56(const vita2d_texture_vertex *p){
    Vec3 a=subtract(point56(p+1),point56(p)),b=subtract(point56(p+2),point56(p));
    return (Vec3){a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};
}
static Vec3 scaled56(Vec3 n,float k){return (Vec3){n.x*k,n.y*k,n.z*k};}
static Vec3 plus56(Vec3 a,Vec3 b){return (Vec3){a.x+b.x,a.y+b.y,a.z+b.z};}
static int parallel56(Vec3 axis,Vec3 n){
    float len=dot(n,n),d=dot(axis,n);
    return len>1.e-10f && d*d>=.99998f*len;
}
static void split_sheets56(unsigned used){
    for(unsigned i=0;i<ng;){
        unsigned mat=groups[i].mat,end=i+1;
        if(!leaf_mask24[mat]||plant412[mat]||groups[i].first<horizon_bsp412){i++;continue;}
        Vec3 anchor=groups[i].mid;
        while(end<ng && groups[end].mat==mat){
            Vec3 delta=subtract(groups[end].mid,anchor);
            if(dot(delta,delta)>512.f*512.f)break;
            end++;
        }
        Vec3 axis={0};float best=0;
        for(unsigned k=i;k<end;k++){
            const Batch *b=groups+k;
            for(unsigned j=0;j<b->n;j++){
                Vec3 n=normal56(face600(b->first+j));float score=dot(n,n);
                if(score>best){best=score;axis=n;}
            }
        }
        if(!(best>1.e-8f)){i=end;continue;}
        axis=scaled56(axis,1.f/sqrtf(best));
        unsigned base=used;float lo=INFINITY,hi=-INFINITY;
        int valid=1;
        for(unsigned k=i;k<end && valid;k++){
            const Batch *b=groups+k;
            first412[k]=used;
            int previous=-1;float last=0;
            for(unsigned j=0;j<b->n;j++){
                const vita2d_texture_vertex *p=face600(b->first+j);
                int sheet=parallel56(axis,normal56(p));
                Vec3 mid=scaled56(plus56(plus56(point56(p),point56(p+1)),point56(p+2)),1.f/3);
                float d=dot(subtract(mid,anchor),axis);
                if(sheet){lo=fminf(lo,d);hi=fmaxf(hi,d);}
                if(previous!=sheet || fabsf(d-last)>.03125f){
                    if(used==LEAF_PARTS412){valid=0;break;}
                    parts412[used++]=(Batch){b->first+j,0,mat,plus56(anchor,scaled56(axis,d)),{0,0,0}};
                    previous=sheet;last=d;
                }
                parts412[used-1].n++;
            }
            count412[k]=used-first412[k];
        }
        if(!valid || hi-lo<=.03125f){
            for(unsigned k=i;k<end;k++)count412[k]=0;
            used=base;
        }
        i=end;
    }
}
