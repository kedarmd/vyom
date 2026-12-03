#include <fcntl.h>
#include <gbm.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <unistd.h>

int main(void) {
  const char *paths[] = {"/dev/dri/renderD128", "/dev/dri/card1"};
  const uint64_t modifiers[] = {
      0x0100000000000001ULL, /* DRM_FORMAT_MOD_INTEL_X_TILED */
      0x0100000000000002ULL, /* DRM_FORMAT_MOD_INTEL_Y_TILED */
      0x0100000000000004ULL, /* DRM_FORMAT_MOD_INTEL_Y_TILED_CCS */
      0x0000000000000000ULL, /* DRM_FORMAT_MOD_LINEAR */
  };
  const uint32_t flags = GBM_BO_USE_SCANOUT | GBM_BO_USE_RENDERING;
  const unsigned sizes[][2] = {{640, 360}, {960, 600}, {1267, 1386}};
  for (size_t p = 0; p < sizeof(paths) / sizeof(paths[0]); ++p) {
    int fd = open(paths[p], O_RDWR | O_CLOEXEC);
    if (fd < 0) { perror(paths[p]); continue; }
    struct gbm_device *dev = gbm_create_device(fd);
    if (!dev) { printf("%s gbm_create_device=FAIL\n", paths[p]); close(fd); continue; }
    printf("%s driver=%s format=AR24 flags=SCANOUT|RENDERING\n",
           paths[p], gbm_device_get_backend_name(dev));
    for (size_t s = 0; s < sizeof(sizes) / sizeof(sizes[0]); ++s) {
      for (size_t m = 0; m < sizeof(modifiers) / sizeof(modifiers[0]); ++m) {
        struct gbm_bo *bo = gbm_bo_create_with_modifiers2(
            dev, sizes[s][0], sizes[s][1], GBM_FORMAT_ARGB8888,
            &modifiers[m], 1, flags);
        printf("  size=%ux%u requested_modifier=0x%016" PRIx64 " allocation=%s",
               sizes[s][0], sizes[s][1], modifiers[m], bo ? "PASS" : "FAIL");
        if (bo) {
          printf(" returned_modifier=0x%016" PRIx64,
                 gbm_bo_get_modifier(bo));
          gbm_bo_destroy(bo);
        }
        puts("");
      }
    }
    gbm_device_destroy(dev);
    close(fd);
  }
  return 0;
}
