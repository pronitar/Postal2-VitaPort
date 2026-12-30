// Reuse contiguous draw runs. Sample the stored geometry once at load time,
// including furniture. A ceiling can be its own cover; test below it.
// Keep the calibrated Monday maps, bunker, cutouts and outdoor runs intact.
static void indoor412(const Cover42 *c){
    if(!c||c->overflow||!c->nr||daylight48)return;
    for(unsigned i=0;i<ng;){
        unsigned start=i,mat=groups[i].mat,grade=shade42[i];
        do{i++;}while(i<ng&&groups[i].mat==mat&&shade42[i]==grade);
        if(grade>2||leaf_mask24[mat])continue;
        unsigned hit=0,n=0,down=0;
        for(unsigned j=start;j<i;j++){
            const Batch *b=groups+j;
            unsigned step=(b->n+5)/6;
            for(unsigned k=step/2;k<b->n;k+=step){
                const vita2d_texture_vertex *v=face600(b->first+k);
                float x=(v[0].x+v[1].x+v[2].x)/3.f;
                float y=(v[0].y+v[1].y+v[2].y)/3.f;
                float z=(v[0].z+v[1].z+v[2].z)/3.f;
                int inside=overhead42(c,x,y,z)||overhead42(c,x,y,z+190);
                if(v[0].z==v[1].z&&v[0].z==v[2].z&&
                   (v[1].x-v[0].x)*(v[2].y-v[0].y)<(v[2].x-v[0].x)*(v[1].y-v[0].y))
                    {down++;if(!inside)inside=overhead42(c,x,y,z-40);}
                // Vertical trim and partitions can sit just beyond
                // the roof edge, or less than 36 units below it.
                if(!inside&&(v[0].z!=v[1].z||v[0].z!=v[2].z)&&
                   (v[0].x==v[1].x||v[0].y==v[1].y))
                    inside=overhead42(c,x-48,y,z-40)||overhead42(c,x+48,y,z-40)||
                           overhead42(c,x,y-48,z-40)||overhead42(c,x,y+48,z-40);
                hit+=inside;n++;
            }
        }
        if(n&&hit*5>=3*n)memset(shade42+start,down*4>=n*3?9:hit*10>=9*n?8:hit*4>=3*n?7:6,i-start);
    }
}

// PVS6 has no terrain material flag. Identify broad exposed surfaces by
// actual triangle spans, not the bounds of many unrelated small objects.
static void landscape_materials415(void){
    for(unsigned i=0;i<ng;i++){
        const Batch *b=groups+i;
        if(b->first>=horizon_bsp412)break;
        if(shade42[i] || leaf_mask24[b->mat] || landscape412[b->mat] ||
           (b->half.x<256.f && b->half.y<256.f))continue;
        for(unsigned j=b->first;j<b->first+b->n && j<horizon_bsp412;j++){
            const vita2d_texture_vertex *v=face600(j);
            float ax=v[1].x-v[0].x,ay=v[1].y-v[0].y,az=v[1].z-v[0].z;
            float bx=v[2].x-v[0].x,by=v[2].y-v[0].y,bz=v[2].z-v[0].z;
            float cross=fabsf(ax*by-ay*bx);
            if(cross>=65536.f && fabsf(ay*bz-az*by)+fabsf(az*bx-ax*bz)<2.f*cross){
                landscape412[b->mat]=1;
                break;
            }
        }
    }
}
