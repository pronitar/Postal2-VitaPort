#ifndef POSTAL_RIG_CACHE_419_H
#define POSTAL_RIG_CACHE_419_H

enum { RIG_VERTICES419=8192, RIG_SCAN419=256*1024, RIG_PROBES419=16 };
_Static_assert(RIG_VERTICES419<UINT16_MAX,"rig cache indices use 16 bits");

/* The loader has already validated record counts and all bone references.
   Compare the complete record before reusing a result, including every
   weight bit and its position in the sum. A crowded hash slot is a miss. */
static uint16_t *rig_alias419(const unsigned char *rig,unsigned count){
    if(!count||count>RIG_VERTICES419)return NULL;
    unsigned capacity=1;
    while(capacity<2*count)capacity*=2;
    uint16_t *alias=malloc(count*sizeof(*alias));
    uint16_t *table=calloc(capacity,sizeof(*table));
    const unsigned char **records=malloc(count*sizeof(*records));
    unsigned reused=0,bytes=0;
    if(!alias||!table||!records)goto fail;
    const unsigned char *p=rig;
    for(unsigned i=0;i<count;i++){
        records[i]=p;
        unsigned weights=model_u32(p);
        if(!weights||weights>256)goto fail;
        unsigned length=4+20*weights;
        if(length>RIG_SCAN419-bytes)goto fail;
        bytes+=length;
        uint32_t hash=2166136261u;
        for(unsigned j=0;j<length;j++)hash=(hash^p[j])*16777619u;
        unsigned key=hash&(capacity-1);
        alias[i]=(uint16_t)i;
        for(unsigned probe=0;probe<RIG_PROBES419;probe++,key=(key+1)&(capacity-1)){
            unsigned candidate=table[key];
            if(!candidate){table[key]=(uint16_t)(i+1);break;}
            const unsigned char *previous=records[candidate-1];
            if(model_u32(previous)==model_u32(p)&&memcmp(p,previous,length)==0){
                alias[i]=(uint16_t)(candidate-1);
                reused++;
                break;
            }
        }
        p+=length;
    }
    free(records);free(table);
    if(reused)return alias;
    free(alias);
    return NULL;
fail:
    free(records);free(table);free(alias);
    return NULL;
}

static void rig_position419(const unsigned char *p,unsigned n,const float *bones,float pos[3]){
    for(unsigned j=0;j<n;j++,p+=20){
        const float *f=bones+12*model_u32(p);
        float w[4];memcpy(w,p+4,16);
        for(unsigned k=0;k<3;k++)
            pos[k]+=f[k]*w[3]+f[3+k]*w[0]+f[6+k]*w[1]+f[9+k]*w[2];
    }
}
#endif