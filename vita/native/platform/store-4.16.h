// Suburbs-1 PC 5100, PVS6 310796/76612/544 only. Classify surfaces
// at load time. Other floors and the bunker use several of the same slots.
static unsigned store416(const Record *r){
    switch(r->mat){
    case 14: case 20: case 27: case 37: case 39: case 49: case 52:
    case 89: case 127: case 140: case 141: case 176: case 206: case 412:
    case 426: break;
    default: return 0;
    }
    int staff=1,hall=1;
    for(unsigned j=0;j<3;j++){
        const vita2d_texture_vertex v=r->v[j];
        staff &= v.x>=-8216.1f && v.x<=-6991.9f && v.y>=-4112.1f && v.y<=-2427.9f &&
                 v.z>=-3744.1f && v.z<=-3404.9f;
        hall &= v.x>=-9367.5f && v.x<=-6303.5f && v.y>=-6449.f && v.y<=-4157.f &&
                v.z>=-3748.f && v.z<=-3462.f;
    }
    if(!staff&&!hall)return 0;
    if(r->mat==426 || r->mat==127)return 9;
    if(staff){
        if(r->mat==89||r->mat==176||r->mat==27)return 6;
        return r->mat==49||r->mat==20?8:7;
    }
    return r->mat==37?8:7;
}
