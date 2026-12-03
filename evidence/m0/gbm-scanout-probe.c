#include <fcntl.h>
#include <gbm.h>
#include <stdio.h>
#include <unistd.h>

int main(void) {
  const char *paths[] = {"/dev/dri/renderD128", "/dev/dri/card1"};
  const uint32_t flags[] = {
      GBM_BO_USE_RENDERING,
      GBM_BO_USE_SCANOUT,
      GBM_BO_USE_SCANOUT | GBM_BO_USE_RENDERING,
  };
  const char *names[] = {"RENDERING", "SCANOUT", "SCANOUT|RENDERING"};
  for (size_t p = 0; p < sizeof(paths) / sizeof(paths[0]); ++p) {
    int fd = open(paths[p], O_RDWR | O_CLOEXEC);
    if (fd < 0) { perror(paths[p]); continue; }
    struct gbm_device *dev = gbm_create_device(fd);
    if (!dev) { printf("%s: gbm_create_device failed\n", paths[p]); close(fd); continue; }
    printf("%s driver=%s\n", paths[p], gbm_device_get_backend_name(dev));
    for (size_t i = 0; i < sizeof(flags) / sizeof(flags[0]); ++i) {
      int supported = gbm_device_is_format_supported(dev, GBM_FORMAT_ARGB8888, flags[i]);
      struct gbm_bo *bo = gbm_bo_create(dev, 640, 360, GBM_FORMAT_ARGB8888, flags[i]);
      printf("  %s supported=%d allocation=%s", names[i], supported, bo ? "PASS" : "FAIL");
      if (bo) {
        printf(" plane_count=%d modifier=0x%llx", gbm_bo_get_plane_count(bo), (unsigned long long)gbm_bo_get_modifier(bo));
        gbm_bo_destroy(bo);
      }
      puts("");
    }
    gbm_device_destroy(dev);
    close(fd);
  }
  return 0;
}
