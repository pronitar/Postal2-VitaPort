// VincesHouse, enclosed stairwell (PC 5100 BSP 3421..3423 and 6319..6321).
static void vince411(Record *r,unsigned count,unsigned i,unsigned *used){
    if(i<46005 || i>46008 || r->mat!=202)return;
    const float room[6]={4296,4504,120,368,-80,344};
    TV42 exterior[128];
    unsigned n=clip_room45(r,exterior,room);
    if(n==UINT32_MAX || *used+n>32)return;
    memcpy(verts+3*(count+*used),exterior,3*n*sizeof(*verts));
    *used+=n;
    r->v[1]=r->v[2]=r->v[0];
}
