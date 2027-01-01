#ifndef P2_LIGHT_UBC_LAYOUT_017_H
#define P2_LIGHT_UBC_LAYOUT_017_H

#include <stdint.h>
#include <string.h>

/* Coordinates count 4x4 BC1 blocks. GXM puts Y into the least significant
 * bit of each pair. A rectangular surface is a row of square Morton tiles
 * along its longer dimension. The eight bytes in each block are unchanged. */
static inline unsigned light_spread017(unsigned v){
    v=(v|(v<<4))&0x0f0fu;
    v=(v|(v<<2))&0x3333u;
    return (v|(v<<1))&0x5555u;
}

static inline unsigned light_ubc_index017(unsigned x,unsigned y,unsigned tile){
    const unsigned mask=tile-1;
    return ((x&~mask)+(y&~mask))*tile + 2u*light_spread017(x&mask) + light_spread017(y&mask);
}

static inline void light_store_bc1_row017(uint8_t *dst,const uint8_t *row,unsigned w,unsigned tile,unsigned y){
    for(unsigned x=0;x<w;x++)memcpy(dst+8u*light_ubc_index017(x,y,tile),row+8u*x,8);
}

#endif
