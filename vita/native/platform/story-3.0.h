#ifndef STORY30_H
#define STORY30_H
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Bounded streaming decoder for the 512x256, 30 Hz RoQ video profile.
   Codebooks survive frame boundaries. Skip keeps the destination buffer
   (two frames back), whereas motion samples the previous frame. */
typedef struct {
    uint32_t pixels[2][256][512], cells[256][4];
    uint8_t quads[256][4], packet[256*1024];
    unsigned frames, chunks, bits, left;
    int dx,dy;
    const uint8_t *pos,*end;
} Roq30;

static unsigned word30(const uint8_t *p){return p[0]+256u*p[1];}
static unsigned byte30(int v){return v<0?0u:v>255?255u:(unsigned)v;}
static int open30(FILE *f){
    uint8_t h[24];
    static const uint8_t expected[24]={132,16,255,255,255,255,30,0,1,16,8,0,0,0,0,0,0,2,0,1,8,0,4,0};
    return fread(h,1,sizeof h,f)==sizeof h&&!memcmp(h,expected,sizeof h);
}
static int book30(Roq30 *r,unsigned arg,unsigned size){
    unsigned n=arg>>8,m=arg&255;
    if(!n)n=256;
    if(!m&&size>6*n)m=256;
    if(size!=6*n+4*m)return 0;
    const uint8_t *p=r->packet;
    for(unsigned i=0;i<n;i++,p+=6){
        int u=p[4]-128,v=p[5]-128;
        for(int j=0;j<4;j++){
            int y=p[j]*256+128;
            r->cells[i][j]=0xff000000u|byte30((y+359*v)>>8)|
                (byte30((y-88*u-183*v)>>8)<<8)|(byte30((y+454*u)>>8)<<16);
        }
    }
    memcpy(r->quads,p,m*4);
    return 1;
}
static void cell30(Roq30 *r,int x,int y,int scale,int code){
    uint32_t *c=r->cells[code];
    for(int j=0;j<scale*2;j++){
        uint32_t *d=&r->pixels[r->frames&1][y+j][x];
        int i=j>=scale?2:0;
        d[0]=c[i];d[scale]=c[i+1];
        if(scale==2){d[1]=d[0];d[3]=d[2];}
    }
}
static int block30(Roq30 *r,int x,int y,int w){
    if(!r->left){
        if(r->end-r->pos<2)return 0;
        r->bits=word30(r->pos);r->pos+=2;r->left=8;
    }
    int type=(r->bits>>(2*--r->left))&3;
    if(type==0)return 1;
    if(type==3&&w==8){
        for(int i=0;i<4;i++)if(!block30(r,x+(i&1)*4,y+(i>>1)*4,4))return 0;
        return 1;
    }
    if(r->pos==r->end)return 0;
    if(type==1){
        int mv=*r->pos++,sx=x+8-(mv>>4)-r->dx,sy=y+8-(mv&15)-r->dy;
        if(sx<0||sy<0||sx>512-w||sy>256-w)return 0;
        for(int j=0;j<w;j++)memcpy(&r->pixels[r->frames&1][y+j][x],
            &r->pixels[(r->frames&1)^1][sy+j][sx],w*4);
    }else{
        const uint8_t *ids;
        if(type==2)ids=r->quads[*r->pos++];
        else {if(r->end-r->pos<4)return 0;ids=r->pos;r->pos+=4;}
        for(int i=0;i<4;i++)cell30(r,x+(i&1)*w/2,y+(i>>1)*w/2,w/4,ids[i]);
    }
    return 1;
}
/* 1 = decoded frame, 0 = clean EOF, -1 = malformed or truncated input */
static int frame30(FILE *f,Roq30 *r){
    uint8_t h[8];
    while(++r->chunks<=16000){
        size_t got=fread(h,1,8,f);
        if(!got&&feof(f)&&r->frames)return 0;
        if(got!=8)return -1;
        unsigned n=word30(h+2)|(word30(h+4)<<16);
        if(n>sizeof r->packet||fread(r->packet,1,n,f)!=n)return -1;
        if(word30(h)==0x1002){
            if(!book30(r,word30(h+6),n))return -1;
            continue;
        }
        if(word30(h)!=0x1011||r->frames>=7200)return -1;
        r->pos=r->packet;r->end=r->pos+n;r->left=0;
        r->dx=(int8_t)h[7];r->dy=(int8_t)h[6];
        for(int y=0;y<256;y+=16)for(int x=0;x<512;x+=16)
            for(int i=0;i<4;i++)if(!block30(r,x+(i&1)*8,y+(i>>1)*8,8))return -1;
        if(!r->frames)memcpy(r->pixels[1],r->pixels[0],sizeof r->pixels[0]);
        r->frames++;
        return 1;
    }
    return -1;
}
#endif
