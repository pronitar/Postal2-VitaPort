#ifndef POSTAL_PFP5_FORMAT_416B
#define POSTAL_PFP5_FORMAT_416B
#include <stdint.h>
#include <string.h>

/* Both the boot probe and the renderer must accept the same PFP5 catalogue. */
#define PFP5_ENTRIES_MAX 224u
#define PFP5_TEXTURES_MAX 128u
static inline int pfp5_header_valid(const uint32_t h[5]){
    return !memcmp(h,"PFP5",4) && h[1]<=131072 &&
        h[2]>0 && h[2]<=PFP5_ENTRIES_MAX &&
        h[3]>0 && h[3]<=PFP5_TEXTURES_MAX &&
        h[4]>0 && h[4]<=33554432;
}
#endif
