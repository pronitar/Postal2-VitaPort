/* Check the six opaque planes against scene21 with light/planes.cjs.
   Cull static batches only. Any box crossing a boundary stays visible.
   Openings are enlarged in XY and treated as infinitely tall. */
typedef struct {float nx,ny;} Edge416;
typedef struct { Edge416 edge[2]; } Portal416;
typedef struct {int active;Portal416 entrance,staff;} Shop416;

static Portal416 portal416(Vec3 eye,float x0,float y0,float x1,float y1){
    const float x[2]={x0-eye.x,x1-eye.x},y[2]={y0-eye.y,y1-eye.y};
    const int outsideX[2]={x[0]>0,x[1]<0},outsideY[2]={y[0]>0,y[1]<0};
    Portal416 p={0};
    unsigned n=0;
    for(int i=0;i<2;i++)for(int j=0;j<2;j++){
        // Two tangents for any eye strictly outside this rectangle.
        if(outsideX[i]==outsideY[j])continue;
        float a=y[j],b=-x[i];
        if(a*(x[0]+x[1])+b*(y[0]+y[1])<0){a=-a;b=-b;}
        p.edge[n++]=(Edge416){a,b};
    }
    return p;
}
static Shop416 shop_view416(Vec3 e,int suburbs){
    Shop416 s={0};
    if(!suburbs || e.x<=-9344 || e.x>=-6320 || e.y<=-6432 || e.y>=-4176 ||
       e.z<=-3728 || e.z>=-3480 || (e.x>=-6864 && e.y<=-5904))return s;
    s.active=1;
    s.entrance=portal416(e,-6848,-6464,-6288,-5920);
    s.staff=portal416(e,-7680,-4176,-7520,-4144);
    return s;
}
static inline int through416(const Portal416 *p,Vec3 d,Vec3 h){
    for(int i=0;i<2;i++){
        float x=p->edge[i].nx,y=p->edge[i].ny;
        if(x*d.x+y*d.y+fabsf(x)*(h.x+2)+fabsf(y)*(h.y+2)<0)return 0;
    }
    return 1;
}
static inline int hidden416(const Shop416 *s,const Batch *b,Vec3 d){
    Vec3 c=b->mid,h=b->half;
    if(c.x+h.x>=-9362 && c.x-h.x<=-6302 && c.y+h.y>=-6450 && c.y-h.y<=-4158 &&
       c.z+h.z>=-3746 && c.z-h.z<=-3462)return 0;
    if(c.y+h.y>=-4178 && through416(&s->staff,d,h))return 0;
    return !through416(&s->entrance,d,h);
}
