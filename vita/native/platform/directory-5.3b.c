#include <psp2/io/dirent.h>
#include <string.h>

/* Keep the VitaSDK's SceIoDirent layout on the C side. One entry per call.
 * The caller owns the directory descriptor and a 256 byte name buffer. */
int p2_next53b(int fd, char *out) {
    SceIoDirent e = {0};
    int rc = sceIoDread(fd, &e);
    if (rc <= 0) return rc;
    size_t n = strnlen(e.d_name, sizeof e.d_name);
    if (!n || n >= sizeof e.d_name || n >= 256) return -1;
    memcpy(out, e.d_name, n + 1);
    return 1;
}
