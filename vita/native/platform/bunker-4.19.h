#ifndef BUNKER_419_H
#define BUNKER_419_H
/* Suburbs-1 PVS6, store basement only. Keep the existing ten fixture
   positions (two sources are nearly coincident at the shaft). */
static const Vec3 bunker_lamps419[]={
        {-2132,524,-6414},{-768,-1488,-7733},{-1196,900,-7774},{-1530,-808,-8272},
        {-7012,-3972,-4270},{-5988,-3404,-4006},{-5012,-2452,-4654},
        {-3476,-806,-8272},{-4004,-1452,-5326},{-7604,-3388,-4270}
    };
/* ABGR for indirect light on stone, red spill, and the fixture itself.
   The daylight grades for the shop and the street are independent. */
static const unsigned bunker_tints419[]={0xff616a85u,0xff7c88e1u,0xff9bb5ffu};

/* Limit spill to a compact triangle under one fixture. Run once during
   level preparation, never during the draw loop. */
static int bunker_lamp419(const Record *r){
    const vita2d_texture_vertex *v=r->v;
    if(v[0].z>=-3900.f||v[1].z>=-3900.f||v[2].z>=-3900.f)return 0;
    for(unsigned i=0;i<sizeof bunker_lamps419/sizeof bunker_lamps419[0];i++){
        const Vec3 p=bunker_lamps419[i];
        unsigned j=0;
        for(;j<3;j++){
            float x=v[j].x-p.x,y=v[j].y-p.y,z=v[j].z-p.z;
            if(!(x*x+y*y+z*z<285.f*285.f))break;
        }
        if(j==3)return 1;
    }
    return 0;
}
#endif

