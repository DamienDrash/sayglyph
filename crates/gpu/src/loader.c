// The Vulkan loader, opened at run time.
//
// ggml's Vulkan back end gets every function through a dispatch table, but links four of them
// directly. A program that links the real loader for them does not start on a computer without
// Vulkan. So they are defined here, and the loader (libvulkan.so.1, vulkan-1.dll) is opened only
// by sayglyph_vk_list (in the model host's separate process) and sayglyph_vk_enable.
//
// Until sayglyph_vk_enable has been called, ggml sees a Vulkan that cannot be initialised and
// registers no device. Afterwards it sees exactly the one device that was chosen: neither a
// second graphics card nor a software device (llvmpipe) can get any work.
//
// Hidden symbols: the real loader must never bind to these definitions.

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <vulkan/vulkan_core.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#define HIDDEN
#else
#include <dlfcn.h>
#define HIDDEN __attribute__((visibility("hidden")))
#endif

// Keep in step with `Raw` in lib.rs.
struct sayglyph_vk_device {
    char name[256];
    char driver[256];
    uint64_t memory;
    uint32_t type;
    uint32_t driver_id;
    uint32_t driver_version;
    uint32_t api_version;
    uint32_t storage_16bit;
    uint8_t uuid[16];
};

static PFN_vkGetInstanceProcAddr real_proc;
static VkInstance used_instance;
static int enabled;
static uint8_t chosen_uuid[16];
static uint32_t chosen_driver;

static PFN_vkGetInstanceProcAddr open_loader(void) {
    if (real_proc) return real_proc;
#ifdef _WIN32
    // Only the system's own folder: never a DLL next to the program or in the current folder.
    HMODULE lib = LoadLibraryExW(L"vulkan-1.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!lib) return NULL;
    real_proc = (PFN_vkGetInstanceProcAddr)(void (*)(void))GetProcAddress(lib, "vkGetInstanceProcAddr");
#else
    void *lib = dlopen("libvulkan.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!lib) return NULL;
    *(void **)&real_proc = dlsym(lib, "vkGetInstanceProcAddr");
#endif
    return real_proc;
}

#define REAL(instance, name) ((PFN_##name)real_proc((instance), #name))

// Name, driver, UUID and features of one device. Needs Vulkan 1.2, as ggml does.
static int describe(VkInstance instance, VkPhysicalDevice device, struct sayglyph_vk_device *out) {
    VkPhysicalDeviceProperties basic;
    REAL(instance, vkGetPhysicalDeviceProperties)(device, &basic);
    memset(out, 0, sizeof *out);
    strncpy(out->name, basic.deviceName, sizeof out->name - 1);
    out->type = (uint32_t)basic.deviceType;
    out->driver_version = basic.driverVersion;
    out->api_version = basic.apiVersion;
    if (basic.apiVersion < VK_API_VERSION_1_2) return 0;

    VkPhysicalDeviceDriverProperties driver = {.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DRIVER_PROPERTIES};
    VkPhysicalDeviceIDProperties id = {.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ID_PROPERTIES};
    VkPhysicalDeviceProperties2 props = {.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2};
    props.pNext = &driver;
    driver.pNext = &id;
    REAL(instance, vkGetPhysicalDeviceProperties2)(device, &props);
    strncpy(out->driver, driver.driverName, sizeof out->driver - 1);
    out->driver_id = (uint32_t)driver.driverID;
    memcpy(out->uuid, id.deviceUUID, sizeof out->uuid);

    VkPhysicalDevice16BitStorageFeatures storage = {.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_16BIT_STORAGE_FEATURES};
    VkPhysicalDeviceFeatures2 features = {.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2};
    features.pNext = &storage;
    REAL(instance, vkGetPhysicalDeviceFeatures2)(device, &features);
    out->storage_16bit = storage.storageBuffer16BitAccess ? 1 : 0;

    VkPhysicalDeviceMemoryProperties memory;
    REAL(instance, vkGetPhysicalDeviceMemoryProperties)(device, &memory);
    for (uint32_t i = 0; i < memory.memoryHeapCount; i++) {
        if ((memory.memoryHeaps[i].flags & VK_MEMORY_HEAP_DEVICE_LOCAL_BIT) && memory.memoryHeaps[i].size > out->memory)
            out->memory = memory.memoryHeaps[i].size;
    }
    return 1;
}

// All devices of the instance, malloc'ed; NULL and 0 on failure.
static VkPhysicalDevice *all_devices(VkInstance instance, uint32_t *count) {
    PFN_vkEnumeratePhysicalDevices enumerate = REAL(instance, vkEnumeratePhysicalDevices);
    *count = 0;
    if (!enumerate || enumerate(instance, count, NULL) != VK_SUCCESS || *count == 0) {
        *count = 0;
        return NULL;
    }
    VkPhysicalDevice *devices = calloc(*count, sizeof *devices);
    if (!devices || enumerate(instance, count, devices) < 0) {
        free(devices);
        *count = 0;
        return NULL;
    }
    return devices;
}

// Lists the devices of this computer. Returns how many were written, or -1 without a usable
// loader. Loads the graphics drivers: call it in a process that may crash.
int sayglyph_vk_list(struct sayglyph_vk_device *out, int max) {
    if (!open_loader()) return -1;
    PFN_vkEnumerateInstanceVersion version = REAL(NULL, vkEnumerateInstanceVersion);
    PFN_vkCreateInstance create = REAL(NULL, vkCreateInstance);
    uint32_t api = 0;
    if (!version || !create || version(&api) != VK_SUCCESS || api < VK_API_VERSION_1_2) return -1;

    VkApplicationInfo app = {.sType = VK_STRUCTURE_TYPE_APPLICATION_INFO};
    app.pApplicationName = "sayglyph";
    app.apiVersion = VK_API_VERSION_1_2;
    VkInstanceCreateInfo info = {.sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO};
    info.pApplicationInfo = &app;
    VkInstance instance = VK_NULL_HANDLE;
    if (create(&info, NULL, &instance) != VK_SUCCESS) return -1;

    uint32_t count;
    VkPhysicalDevice *devices = all_devices(instance, &count);
    int n = 0;
    for (uint32_t i = 0; i < count && n < max; i++) {
        describe(instance, devices[i], &out[n]);
        n++;
    }
    free(devices);
    REAL(instance, vkDestroyInstance)(instance, NULL);
    return n;
}

// Lets ggml use Vulkan from now on, with this one device. Call it before ggml lists its devices
// (it does so once, on first use). Returns 0 without a loader.
int sayglyph_vk_enable(const uint8_t uuid[16], uint32_t driver_id) {
    if (!open_loader()) return 0;
    memcpy(chosen_uuid, uuid, sizeof chosen_uuid);
    chosen_driver = driver_id;
    enabled = 1;
    return 1;
}

static VKAPI_ATTR VkResult VKAPI_CALL no_vulkan(uint32_t *version) {
    (void)version;
    return VK_ERROR_INITIALIZATION_FAILED;
}

static VKAPI_ATTR VkResult VKAPI_CALL create_instance(const VkInstanceCreateInfo *info,
                                                      const VkAllocationCallbacks *alloc, VkInstance *instance) {
    VkResult r = REAL(NULL, vkCreateInstance)(info, alloc, instance);
    if (r == VK_SUCCESS) used_instance = *instance;
    return r;
}

static VKAPI_ATTR VkResult VKAPI_CALL chosen_device_only(VkInstance instance, uint32_t *count,
                                                         VkPhysicalDevice *out) {
    uint32_t total, room = *count;
    VkPhysicalDevice *devices = all_devices(instance, &total);
    *count = 0;
    for (uint32_t i = 0; i < total; i++) {
        struct sayglyph_vk_device d;
        if (!describe(instance, devices[i], &d) || d.driver_id != chosen_driver ||
            memcmp(d.uuid, chosen_uuid, sizeof chosen_uuid) != 0)
            continue;
        if (!out) {
            *count = 1;
        } else if (room >= 1) {
            out[0] = devices[i];
            *count = 1;
        }
        break;
    }
    free(devices);
    return VK_SUCCESS;
}

// The functions ggml links directly.

HIDDEN VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL vkGetInstanceProcAddr(VkInstance instance, const char *name) {
    if (!enabled) return strcmp(name, "vkEnumerateInstanceVersion") == 0 ? (PFN_vkVoidFunction)no_vulkan : NULL;
    if (strcmp(name, "vkGetInstanceProcAddr") == 0) return (PFN_vkVoidFunction)vkGetInstanceProcAddr;
    if (strcmp(name, "vkCreateInstance") == 0) return (PFN_vkVoidFunction)create_instance;
    if (strcmp(name, "vkEnumeratePhysicalDevices") == 0) return (PFN_vkVoidFunction)chosen_device_only;
    return real_proc(instance, name);
}

HIDDEN VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL vkGetDeviceProcAddr(VkDevice device, const char *name) {
    return REAL(used_instance, vkGetDeviceProcAddr)(device, name);
}

HIDDEN VKAPI_ATTR void VKAPI_CALL vkGetPhysicalDeviceFeatures2(VkPhysicalDevice device,
                                                               VkPhysicalDeviceFeatures2 *features) {
    REAL(used_instance, vkGetPhysicalDeviceFeatures2)(device, features);
}

HIDDEN VKAPI_ATTR void VKAPI_CALL vkCmdCopyBuffer(VkCommandBuffer commands, VkBuffer src, VkBuffer dst,
                                                  uint32_t count, const VkBufferCopy *regions) {
    static PFN_vkCmdCopyBuffer copy;
    if (!copy) copy = REAL(used_instance, vkCmdCopyBuffer);
    copy(commands, src, dst, count, regions);
}
