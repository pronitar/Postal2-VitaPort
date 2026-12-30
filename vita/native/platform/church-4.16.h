// Church and PL-Church. The caller checks PVS6 counts, map and material.
// Clip the terrain shelf only inside the west wall of the meeting room.
static void churchclip411(Record *r,unsigned count,unsigned *used){
    if(r->v[0].x < -8107 || r->v[0].x > -8105 ||
       r->v[0].y < 9049 || r->v[0].y > 9435)return;
    const float room[6]={-7960,-7912,9144,9608,-1636,-1316};
    TV42 exterior[128];
    unsigned n=clip_room45(r,exterior,room);
    if(n==UINT32_MAX || *used+n>32)return;
    memcpy(verts+3*(count+*used),exterior,3*n*sizeof(*verts));
    *used+=n;
    r->v[1]=r->v[2]=r->v[0];
}
