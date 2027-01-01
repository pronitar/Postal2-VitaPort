/* Raw SceCtrlData axes. Use a circular centre and continuous radial response.
   The C side supplies rates, the VM integrates them once using simulation dt. */
static void pair54(unsigned raw_x,unsigned raw_y,float *x,float *y) {
    float a=((int)raw_x-128)/128.f,b=((int)raw_y-128)/128.f;
    float r=sqrtf(a*a+b*b);
    const float dead=0.16f;
    if(r<=dead){*x=*y=0;return;}
    float gain=(fminf(r,0.98f)-dead)/((0.98f-dead)*r);
    *x=a*gain;*y=b*gain;
}
static void axes54(float out[4],unsigned lx,unsigned ly,unsigned rx,unsigned ry,int sensitivity,int invert){
    float right,down,turn,look;
    pair54(lx,ly,&right,&down);pair54(rx,ry,&turn,&look);
    float gain=.01f*fminf(LOOK_MAX020,fmaxf(LOOK_MIN020,sensitivity));
    out[0]=-down;out[1]=right;
    out[2]=turn*2.1f*gain;
    out[3]=look*(invert?1.f:-1.f)*1.8f*gain;
}
