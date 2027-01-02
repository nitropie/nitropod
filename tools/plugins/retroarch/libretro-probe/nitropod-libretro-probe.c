#define _POSIX_C_SOURCE 200809L

#include <dirent.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#ifndef O_NOFOLLOW
#define O_NOFOLLOW 0
#endif

#define RETRO_NUM_CORE_OPTION_VALUES_MAX 128
#define PROBE_MAX_OPTIONS 4096
#define PROBE_MAX_CATEGORIES 1024
#define PROBE_MAX_VARIABLE_VALUES 1024
#define PROBE_DEFAULT_TIMEOUT 10

_Static_assert(ATOMIC_POINTER_LOCK_FREE == 2, "pointer atomics must be lock-free");

enum {
   RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY = 9, RETRO_ENVIRONMENT_SET_PIXEL_FORMAT = 10,
   RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS = 11, RETRO_ENVIRONMENT_SET_VARIABLES = 16,
   RETRO_ENVIRONMENT_GET_LOG_INTERFACE = 27,
   RETRO_ENVIRONMENT_GET_CORE_ASSETS_DIRECTORY = 30,
   RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY = 31,
   RETRO_ENVIRONMENT_SET_CONTROLLER_INFO = 35, RETRO_ENVIRONMENT_SET_MEMORY_MAPS = 36,
   RETRO_ENVIRONMENT_GET_LANGUAGE = 39,
   RETRO_ENVIRONMENT_SET_SUPPORT_ACHIEVEMENTS = 42,
   RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION = 52,
   RETRO_ENVIRONMENT_SET_CORE_OPTIONS = 53, RETRO_ENVIRONMENT_SET_CORE_OPTIONS_INTL = 54,
   RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2 = 67, RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL = 68,
   RETRO_ENVIRONMENT_EXPERIMENTAL = 0x10000,
   RETRO_LANGUAGE_ENGLISH = 0
};

enum retro_pixel_format {
   RETRO_PIXEL_FORMAT_XRGB8888 = 1, RETRO_PIXEL_FORMAT_RGB565 = 2
};

enum retro_log_level {
   RETRO_LOG_DEBUG = 0, RETRO_LOG_INFO = 1, RETRO_LOG_WARN = 2, RETRO_LOG_ERROR = 3
};

typedef bool (*retro_environment_t)(unsigned cmd, void *data);
typedef void (*retro_video_refresh_t)(const void *data, unsigned width, unsigned height, size_t pitch);
typedef void (*retro_audio_sample_t)(int16_t left, int16_t right);
typedef size_t (*retro_audio_sample_batch_t)(const int16_t *data, size_t frames);
typedef void (*retro_input_poll_t)(void);
typedef int16_t (*retro_input_state_t)(unsigned port, unsigned device, unsigned index, unsigned id);
typedef void (*retro_log_printf_t)(enum retro_log_level level, const char *fmt, ...);

struct retro_log_callback { retro_log_printf_t log; };
struct retro_variable { const char *key, *value; };
struct retro_core_option_value { const char *value, *label; };

struct retro_core_option_definition {
   const char *key, *desc, *info;
   struct retro_core_option_value values[RETRO_NUM_CORE_OPTION_VALUES_MAX];
   const char *default_value;
};

struct retro_core_option_v2_category { const char *key, *desc, *info; };

struct retro_core_option_v2_definition {
   const char *key, *desc, *desc_categorized, *info, *info_categorized, *category_key;
   struct retro_core_option_value values[RETRO_NUM_CORE_OPTION_VALUES_MAX];
   const char *default_value;
};

struct retro_core_options_v2 {
   struct retro_core_option_v2_category *categories;
   struct retro_core_option_v2_definition *definitions;
};

struct retro_core_options_intl {
   struct retro_core_option_definition *us, *local;
};

struct retro_core_options_v2_intl { struct retro_core_options_v2 *us, *local; };

struct retro_system_info {
   const char *library_name, *library_version, *valid_extensions;
   bool need_fullpath, block_extract;
};

struct retro_game_info {
   const char *path;
   const void *data;
   size_t size;
   const char *meta;
};

typedef void (*retro_set_environment_fn)(retro_environment_t);
typedef void (*retro_set_video_refresh_fn)(retro_video_refresh_t);
typedef void (*retro_set_audio_sample_fn)(retro_audio_sample_t);
typedef void (*retro_set_audio_sample_batch_fn)(retro_audio_sample_batch_t);
typedef void (*retro_set_input_poll_fn)(retro_input_poll_t);
typedef void (*retro_set_input_state_fn)(retro_input_state_t);
typedef void (*retro_lifecycle_fn)(void);
typedef void (*retro_get_system_info_fn)(struct retro_system_info *info);
typedef bool (*retro_load_game_fn)(const struct retro_game_info *info);

struct probe_value { char *value, *label; };

struct probe_option {
   char *key, *desc, *desc_categorized, *info, *info_categorized, *category_key, *default_value;
   struct probe_value *values;
   size_t value_count;
};

struct probe_category { char *key, *desc, *info; };

struct probe_capture {
   struct probe_category *categories;
   struct probe_option *options;
   size_t category_count, category_capacity, option_count, option_capacity;
   const char *callback, *phase;
};

struct command_line {
   const char *core_path, *output_path, *content_path;
   unsigned int timeout_seconds;
   bool allow_init;
};

struct pending_output { char *temp_path; const char *final_path; bool is_file; mode_t mode; };

static struct probe_capture capture;
static const char *active_phase = "retro_set_environment";
static bool capture_failed = false;
static char failure_detail[256];
static _Atomic(char *) active_temp_path = NULL;
static _Atomic(char *) active_temp_dir = NULL;
static char *temp_directory_path = NULL;
static bool content_enabled = false;

static void fail_capture(const char *message) {
   if (!capture_failed) {
      snprintf(failure_detail, sizeof failure_detail, "%s", message);
      capture_failed = true;
   }
}

static bool valid_utf8(const char *text) {
   const unsigned char *cursor = (const unsigned char *)text;
   while (*cursor != '\0') {
      unsigned char lead = *cursor++;
      unsigned char low = 0x80;
      unsigned char high = 0xbf;
      int extra;
      int index;
      if (lead < 0x80)
         continue;
      if (lead >= 0xc2 && lead <= 0xdf)
         extra = 1;
      else if (lead >= 0xe0 && lead <= 0xef) {
         extra = 2;
         if (lead == 0xe0)
            low = 0xa0;
         else if (lead == 0xed)
            high = 0x9f;
      } else if (lead >= 0xf0 && lead <= 0xf4) {
         extra = 3;
         if (lead == 0xf0)
            low = 0x90;
         else if (lead == 0xf4)
            high = 0x8f;
      } else
         return false;
      if (*cursor < low || *cursor > high)
         return false;
      cursor++;
      for (index = 1; index < extra; index++) {
         if (*cursor < 0x80 || *cursor > 0xbf)
            return false;
         cursor++;
      }
   }
   return true;
}

static void clear_capture(struct probe_capture *value) {
   size_t index;
   for (index = 0; index < value->option_count; index++) {
      struct probe_option *option = &value->options[index];
      size_t value_index;
      free(option->key);
      free(option->desc);
      free(option->desc_categorized);
      free(option->info);
      free(option->info_categorized);
      free(option->category_key);
      free(option->default_value);
      for (value_index = 0; value_index < option->value_count; value_index++) {
         free(option->values[value_index].value);
         free(option->values[value_index].label);
      }
      free(option->values);
   }
   free(value->options);
   for (index = 0; index < value->category_count; index++) {
      free(value->categories[index].key);
      free(value->categories[index].desc);
      free(value->categories[index].info);
   }
   free(value->categories);
   memset(value, 0, sizeof *value);
}

static void *grow_array(void *items, size_t *capacity, size_t needed, size_t item_size) {
   size_t new_capacity;
   void *grown;
   if (needed <= *capacity)
      return items;
   new_capacity = *capacity == 0 ? 4 : *capacity;
   while (new_capacity < needed) {
      if (new_capacity > SIZE_MAX / 2) {
         fail_capture("core option capture is too large");
         return NULL;
      }
      new_capacity *= 2;
   }
   if (item_size != 0 && new_capacity > SIZE_MAX / item_size) {
      fail_capture("core option capture is too large");
      return NULL;
   }
   grown = realloc(items, new_capacity * item_size);
   if (grown == NULL) {
      fail_capture("out of memory while capturing core options");
      return NULL;
   }
   *capacity = new_capacity;
   return grown;
}

static bool copy_span(const char *start, size_t length, char **destination, const char *empty_message) {
   char *copy;
   if (length == 0 && empty_message != NULL) {
      fail_capture(empty_message);
      return false;
   }
   copy = malloc(length + 1);
   if (copy == NULL) {
      fail_capture("out of memory while capturing core options");
      return false;
   }
   memcpy(copy, start, length);
   copy[length] = '\0';
   if (!valid_utf8(copy)) {
      free(copy);
      fail_capture("core option text is not valid UTF-8");
      return false;
   }
   *destination = copy;
   return true;
}

static bool copy_text(const char *source, char **destination) {
   *destination = NULL;
   return source == NULL || copy_span(source, strlen(source), destination, NULL);
}

static bool trimmed_text(const char *start, const char *end, char **destination, bool allow_empty) {
   while (start < end && (*start == ' ' || *start == '\t'))
      start++;
   while (end > start && (end[-1] == ' ' || end[-1] == '\t'))
      end--;
   return copy_span(start, (size_t)(end - start), destination,
      allow_empty ? NULL : "core variable has an empty value");
}

static struct probe_value *append_value_slot(struct probe_option *option, size_t *capacity) {
   struct probe_value *grown;
   if (option->value_count >= PROBE_MAX_VARIABLE_VALUES) {
      fail_capture("core option has too many values");
      return NULL;
   }
   grown = grow_array(option->values, capacity, option->value_count + 1, sizeof *grown);
   if (grown == NULL)
      return NULL;
   option->values = grown;
   memset(&grown[option->value_count], 0, sizeof *grown);
   return &grown[option->value_count++];
}

static bool append_value(struct probe_option *option, size_t *capacity, const char *value, const char *label) {
   struct probe_value *slot = append_value_slot(option, capacity);
   return slot != NULL && copy_text(value, &slot->value) && copy_text(label, &slot->label);
}

static bool append_trimmed_value(struct probe_option *option, size_t *capacity, const char *start, const char *end) {
   struct probe_value *slot = append_value_slot(option, capacity);
   return slot != NULL && trimmed_text(start, end, &slot->value, false);
}

static void fail_option(const struct probe_option *option, const char *problem) {
   char message[sizeof failure_detail];
   snprintf(message, sizeof message, "core option \"%s\" %s", option->key, problem);
   fail_capture(message);
}

static bool copy_values(const struct retro_core_option_value *values, struct probe_option *option) {
   size_t capacity = 0;
   size_t skipped = 0;
   size_t index;
   for (index = 0; index < RETRO_NUM_CORE_OPTION_VALUES_MAX && values[index].value != NULL; index++) {
      if (values[index].value[0] == '\0') {
         skipped++;
         continue;
      }
      if (!append_value(option, &capacity, values[index].value, values[index].label))
         return false;
   }
   if (skipped > 0)
      fprintf(stderr, "nitropod-libretro-probe: note: core option \"%s\" skipped %zu empty values\n",
              option->key, skipped);
   if (option->value_count == 0) {
      fail_option(option, "has no values");
      return false;
   }
   return true;
}

static struct probe_option *append_option(struct probe_capture *target, const char *key) {
   struct probe_option *grown;
   struct probe_option *option;
   if (key == NULL || key[0] == '\0') {
      fail_capture("core option has an empty key");
      return NULL;
   }
   if (target->option_count >= PROBE_MAX_OPTIONS) {
      fail_capture("too many core options");
      return NULL;
   }
   grown = grow_array(target->options, &target->option_capacity, target->option_count + 1, sizeof *grown);
   if (grown == NULL)
      return NULL;
   target->options = grown;
   option = &target->options[target->option_count++];
   memset(option, 0, sizeof *option);
   if (!copy_text(key, &option->key))
      return NULL;
   return option;
}

static bool fill_v1_option(struct probe_option *option, const struct retro_core_option_definition *definition) {
   return copy_text(definition->desc, &option->desc)
      && copy_text(definition->info, &option->info)
      && copy_values(definition->values, option)
      && copy_text(definition->default_value, &option->default_value);
}

static bool fill_v2_option(struct probe_option *option, const struct retro_core_option_v2_definition *definition) {
   return copy_text(definition->desc, &option->desc)
      && copy_text(definition->desc_categorized, &option->desc_categorized)
      && copy_text(definition->info, &option->info)
      && copy_text(definition->info_categorized, &option->info_categorized)
      && copy_text(definition->category_key, &option->category_key)
      && copy_values(definition->values, option)
      && copy_text(definition->default_value, &option->default_value);
}

static bool capture_v1_options(struct probe_capture *target, const struct retro_core_option_definition *definitions) {
   size_t index;
   if (definitions == NULL)
      return true;
   for (index = 0; index < PROBE_MAX_OPTIONS; index++) {
      struct probe_option *option;
      if (definitions[index].key == NULL)
         return true;
      option = append_option(target, definitions[index].key);
      if (option == NULL || !fill_v1_option(option, &definitions[index]))
         return false;
   }
   fail_capture("too many core options");
   return false;
}

static bool capture_v2_categories(struct probe_capture *target, const struct retro_core_option_v2_category *categories) {
   size_t index;
   if (categories == NULL)
      return true;
   for (index = 0; index < PROBE_MAX_CATEGORIES; index++) {
      struct probe_category *grown;
      struct probe_category *category;
      if (categories[index].key == NULL)
         return true;
      if (categories[index].key[0] == '\0') {
         fail_capture("core option category has an empty key");
         return false;
      }
      if (target->category_count >= PROBE_MAX_CATEGORIES) {
         fail_capture("too many core option categories");
         return false;
      }
      grown = grow_array(target->categories, &target->category_capacity, target->category_count + 1, sizeof *grown);
      if (grown == NULL)
         return false;
      target->categories = grown;
      category = &target->categories[target->category_count++];
      memset(category, 0, sizeof *category);
      if (!copy_text(categories[index].key, &category->key)
            || !copy_text(categories[index].desc, &category->desc)
            || !copy_text(categories[index].info, &category->info))
         return false;
   }
   fail_capture("too many core option categories");
   return false;
}

static bool capture_v2_options(struct probe_capture *target, const struct retro_core_options_v2 *options) {
   size_t index;
   if (options == NULL)
      return true;
   if (!capture_v2_categories(target, options->categories))
      return false;
   if (options->definitions == NULL)
      return true;
   for (index = 0; index < PROBE_MAX_OPTIONS; index++) {
      struct probe_option *option;
      if (options->definitions[index].key == NULL)
         return true;
      option = append_option(target, options->definitions[index].key);
      if (option == NULL || !fill_v2_option(option, &options->definitions[index]))
         return false;
   }
   fail_capture("too many core options");
   return false;
}

static bool fill_variable_option(struct probe_option *option, const struct retro_variable *variable) {
   const char *value = variable->value;
   const char *semicolon;
   const char *segment;
   size_t capacity = 0;
   if (value == NULL) {
      fail_capture("core variable has no value string");
      return false;
   }
   semicolon = strchr(value, ';');
   if (semicolon == NULL) {
      fail_capture("core variable is missing ';'");
      return false;
   }
   if (!trimmed_text(value, semicolon, &option->desc, true))
      return false;
   segment = semicolon + 1;
   for (;;) {
      const char *cursor = segment;
      while (*cursor != '|' && *cursor != '\0')
         cursor++;
      if (!append_trimmed_value(option, &capacity, segment, cursor))
         return false;
      if (*cursor == '\0')
         break;
      segment = cursor + 1;
   }
   return copy_text(option->values[0].value, &option->default_value);
}

static bool capture_variables(struct probe_capture *target, const struct retro_variable *variables) {
   size_t index;
   if (variables == NULL)
      return true;
   for (index = 0; index < PROBE_MAX_OPTIONS; index++) {
      struct probe_option *option;
      if (variables[index].key == NULL)
         return true;
      option = append_option(target, variables[index].key);
      if (option == NULL || !fill_variable_option(option, &variables[index]))
         return false;
   }
   fail_capture("too many core options");
   return false;
}

static void noop_log(enum retro_log_level level, const char *fmt, ...) {
   (void)level;
   (void)fmt;
}

static bool probe_environment(unsigned cmd, void *data) {
   struct probe_capture next;
   const char *callback;
   bool okay;
   if (content_enabled) {
      switch (cmd) {
         case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT: {
            const enum retro_pixel_format *format = data;
            if (format == NULL)
               return false;
            return *format == RETRO_PIXEL_FORMAT_XRGB8888
               || *format == RETRO_PIXEL_FORMAT_RGB565;
         }
         case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
         case RETRO_ENVIRONMENT_GET_CORE_ASSETS_DIRECTORY:
         case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
            if (data == NULL || temp_directory_path == NULL)
               return false;
            *(const char **)data = temp_directory_path;
            return true;
         case RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS:
         case RETRO_ENVIRONMENT_SET_CONTROLLER_INFO:
         case RETRO_ENVIRONMENT_SET_MEMORY_MAPS:
         case RETRO_ENVIRONMENT_SET_MEMORY_MAPS | RETRO_ENVIRONMENT_EXPERIMENTAL:
         case RETRO_ENVIRONMENT_SET_SUPPORT_ACHIEVEMENTS:
         case RETRO_ENVIRONMENT_SET_SUPPORT_ACHIEVEMENTS | RETRO_ENVIRONMENT_EXPERIMENTAL:
            return true;
         default:
            break;
      }
   }
   if (cmd == RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION
         || cmd == RETRO_ENVIRONMENT_GET_LANGUAGE
         || cmd == RETRO_ENVIRONMENT_GET_LOG_INTERFACE) {
      if (data == NULL)
         return false;
      if (cmd == RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION)
         *(unsigned int *)data = 2;
      else if (cmd == RETRO_ENVIRONMENT_GET_LANGUAGE)
         *(unsigned int *)data = RETRO_LANGUAGE_ENGLISH;
      else
         ((struct retro_log_callback *)data)->log = noop_log;
      return true;
   }
   if (capture_failed)
      return false;
   memset(&next, 0, sizeof next);
   switch (cmd) {
      case RETRO_ENVIRONMENT_SET_VARIABLES:
         callback = "SET_VARIABLES";
         okay = capture_variables(&next, data);
         break;
      case RETRO_ENVIRONMENT_SET_CORE_OPTIONS:
         callback = "SET_CORE_OPTIONS";
         okay = capture_v1_options(&next, data);
         break;
      case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_INTL:
         callback = "SET_CORE_OPTIONS_INTL";
         okay = data == NULL || capture_v1_options(&next, ((const struct retro_core_options_intl *)data)->us);
         break;
      case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2:
         callback = "SET_CORE_OPTIONS_V2";
         okay = capture_v2_options(&next, data);
         break;
      case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL:
         callback = "SET_CORE_OPTIONS_V2_INTL";
         okay = data == NULL || capture_v2_options(&next, ((const struct retro_core_options_v2_intl *)data)->us);
         break;
      default:
         return false;
   }
   if (!okay) {
      clear_capture(&next);
      return false;
   }
   next.callback = callback;
   next.phase = active_phase;
   clear_capture(&capture);
   capture = next;
   return true;
}

static void noop_video_refresh(const void *data, unsigned width, unsigned height, size_t pitch) {
   (void)data;
   (void)width;
   (void)height;
   (void)pitch;
}

static void noop_audio_sample(int16_t left, int16_t right) {
   (void)left;
   (void)right;
}

static size_t noop_audio_sample_batch(const int16_t *data, size_t frames) {
   (void)data;
   return frames;
}

static void noop_input_poll(void) {
}

static int16_t noop_input_state(unsigned port, unsigned device, unsigned index, unsigned id) {
   (void)port;
   (void)device;
   (void)index;
   (void)id;
   return 0;
}

static void load_symbol(void *library, const char *name, void *destination, size_t size) {
   void *symbol;
   memset(destination, 0, size);
   dlerror();
   symbol = dlsym(library, name);
   if (dlerror() != NULL || symbol == NULL || size > sizeof symbol)
      return;
   memcpy(destination, &symbol, size);
}

static void register_optional_callbacks(void *library) {
   retro_set_video_refresh_fn set_video;
   retro_set_audio_sample_fn set_audio;
   retro_set_audio_sample_batch_fn set_batch;
   retro_set_input_poll_fn set_poll;
   retro_set_input_state_fn set_state;
   load_symbol(library, "retro_set_video_refresh", &set_video, sizeof set_video);
   if (set_video != NULL)
      set_video(noop_video_refresh);
   load_symbol(library, "retro_set_audio_sample", &set_audio, sizeof set_audio);
   if (set_audio != NULL)
      set_audio(noop_audio_sample);
   load_symbol(library, "retro_set_audio_sample_batch", &set_batch, sizeof set_batch);
   if (set_batch != NULL)
      set_batch(noop_audio_sample_batch);
   load_symbol(library, "retro_set_input_poll", &set_poll, sizeof set_poll);
   if (set_poll != NULL)
      set_poll(noop_input_poll);
   load_symbol(library, "retro_set_input_state", &set_state, sizeof set_state);
   if (set_state != NULL)
      set_state(noop_input_state);
}

static void remove_temp_tree(const char *path) {
   struct stat metadata;
   if (lstat(path, &metadata) != 0)
      return;
   if (S_ISDIR(metadata.st_mode)) {
      DIR *directory = opendir(path);
      if (directory != NULL) {
         struct dirent *entry;
         while ((entry = readdir(directory)) != NULL) {
            size_t length;
            char *child;
            if (strcmp(entry->d_name, ".") == 0 || strcmp(entry->d_name, "..") == 0)
               continue;
            length = strlen(path) + strlen(entry->d_name) + 2;
            child = malloc(length);
            if (child == NULL)
               continue;
            snprintf(child, length, "%s/%s", path, entry->d_name);
            remove_temp_tree(child);
            free(child);
         }
         (void)closedir(directory);
      }
      (void)rmdir(path);
   } else
      (void)unlink(path);
}

static void discard_temp_directory(void) {
   char *path = temp_directory_path;
   if (path == NULL)
      return;
   remove_temp_tree(path);
   atomic_store_explicit(&active_temp_dir, NULL, memory_order_release);
   free(path);
   temp_directory_path = NULL;
}

static bool create_temp_directory(void) {
   static const char suffix[] = "nitropod-libretro-probe.XXXXXX";
   const char *base = getenv("TMPDIR");
   size_t base_length;
   bool separator;
   char *template;
   if (base == NULL || base[0] == '\0')
      base = "/tmp";
   base_length = strlen(base);
   separator = base[base_length - 1] != '/';
   template = malloc(base_length + (separator ? 1 : 0) + sizeof suffix);
   if (template == NULL) {
      fprintf(stderr, "nitropod-libretro-probe: cannot create temporary directory: out of memory\n");
      return false;
   }
   snprintf(template, base_length + (separator ? 1 : 0) + sizeof suffix,
      "%s%s%s", base, separator ? "/" : "", suffix);
   if (mkdtemp(template) == NULL) {
      int error = errno;
      fprintf(stderr, "nitropod-libretro-probe: cannot create temporary directory under \"%s\": %s\n",
         base, strerror(error));
      free(template);
      return false;
   }
   temp_directory_path = template;
   atomic_store_explicit(&active_temp_dir, template, memory_order_release);
   return true;
}

static bool open_content_file(const char *path, int *descriptor, size_t *length) {
   struct stat metadata;
   int error;
   int fd;
   if (lstat(path, &metadata) != 0) {
      error = errno;
      fprintf(stderr, "nitropod-libretro-probe: cannot read content \"%s\": %s\n",
         path, strerror(error));
      return false;
   }
   if (!S_ISREG(metadata.st_mode)) {
      fprintf(stderr,
         "nitropod-libretro-probe: cannot read content \"%s\": unsupported non-regular file\n",
         path);
      return false;
   }
   fd = open(path, O_RDONLY | O_NOFOLLOW);
   if (fd < 0) {
      error = errno;
      fprintf(stderr, "nitropod-libretro-probe: cannot read content \"%s\": %s\n",
         path, strerror(error));
      return false;
   }
   if (fstat(fd, &metadata) != 0) {
      error = errno;
      (void)close(fd);
      fprintf(stderr, "nitropod-libretro-probe: cannot read content \"%s\": %s\n",
         path, strerror(error));
      return false;
   }
   if (!S_ISREG(metadata.st_mode) || metadata.st_size < 0) {
      (void)close(fd);
      fprintf(stderr,
         "nitropod-libretro-probe: cannot read content \"%s\": unsupported non-regular file\n",
         path);
      return false;
   }
   *descriptor = fd;
   *length = (size_t)metadata.st_size;
   return true;
}

static bool prepare_game_info(const char *path, bool need_fullpath,
      struct retro_game_info *game_info, unsigned char **owned_data) {
   int fd;
   int error;
   size_t length;
   size_t offset = 0;
   unsigned char *buffer;
   memset(game_info, 0, sizeof *game_info);
   game_info->path = path;
   *owned_data = NULL;
   if (!open_content_file(path, &fd, &length))
      return false;
   if (need_fullpath) {
      (void)close(fd);
      return true;
   }
   buffer = malloc(length == 0 ? 1 : length);
   if (buffer == NULL) {
      (void)close(fd);
      fprintf(stderr, "nitropod-libretro-probe: cannot read content \"%s\": out of memory\n", path);
      return false;
   }
   while (offset < length) {
      ssize_t got = read(fd, buffer + offset, length - offset);
      if (got < 0) {
         if (errno == EINTR)
            continue;
         error = errno;
         (void)close(fd);
         free(buffer);
         fprintf(stderr, "nitropod-libretro-probe: cannot read content \"%s\": %s\n",
            path, strerror(error));
         return false;
      }
      if (got == 0)
         break;
      offset += (size_t)got;
   }
   (void)close(fd);
   game_info->data = buffer;
   game_info->size = offset;
   *owned_data = buffer;
   return true;
}

static bool run_content_phase(void *library, const struct command_line *options) {
   retro_lifecycle_fn initialize = NULL;
   retro_lifecycle_fn deinitialize = NULL;
   retro_get_system_info_fn get_system_info = NULL;
   retro_load_game_fn load_game = NULL;
   retro_lifecycle_fn unload_game = NULL;
   struct retro_system_info sys_info;
   struct retro_game_info game_info;
   unsigned char *content_data = NULL;
   bool initialized = false;
   bool okay = true;
   register_optional_callbacks(library);
   load_symbol(library, "retro_init", &initialize, sizeof initialize);
   if (initialize == NULL) {
      fail_capture("missing retro_init");
      return false;
   }
   load_symbol(library, "retro_deinit", &deinitialize, sizeof deinitialize);
   active_phase = "retro_init";
   initialize();
   initialized = true;
   if (capture_failed)
      okay = false;
   else {
      memset(&sys_info, 0, sizeof sys_info);
      load_symbol(library, "retro_get_system_info", &get_system_info, sizeof get_system_info);
      if (get_system_info == NULL) {
         fail_capture("missing retro_get_system_info");
         okay = false;
      } else {
         get_system_info(&sys_info);
         if (!prepare_game_info(options->content_path, sys_info.need_fullpath,
               &game_info, &content_data))
            okay = false;
         else {
            load_symbol(library, "retro_load_game", &load_game, sizeof load_game);
            load_symbol(library, "retro_unload_game", &unload_game, sizeof unload_game);
            active_phase = "retro_load_game";
            if (load_game == NULL) {
               fail_capture("missing retro_load_game");
               okay = false;
            } else if (!load_game(&game_info)) {
               fail_capture("retro_load_game failed");
               okay = false;
            } else if (unload_game != NULL)
               unload_game();
         }
      }
   }
   if (initialized && deinitialize != NULL)
      deinitialize();
   free(content_data);
   if (capture_failed)
      okay = false;
   return okay;
}

static void timeout_handler(int signal_number) {
   static const char message[] = "nitropod-libretro-probe: timed out\n";
   char *path;
   ssize_t ignored;
   (void)signal_number;
   path = atomic_load_explicit(&active_temp_path, memory_order_acquire);
   if (path != NULL)
      (void)unlink(path);
   path = atomic_load_explicit(&active_temp_dir, memory_order_acquire);
   if (path != NULL)
      (void)rmdir(path);
   ignored = write(STDERR_FILENO, message, sizeof message - 1);
   (void)ignored;
   _exit(124);
}

static bool parse_timeout(const char *text, unsigned int *seconds) {
   unsigned long long value = 0;
   const char *cursor;
   if (text == NULL || text[0] == '\0')
      return false;
   for (cursor = text; *cursor != '\0'; cursor++) {
      unsigned int digit;
      if (*cursor < '0' || *cursor > '9')
         return false;
      digit = (unsigned int)(*cursor - '0');
      if (value > ((unsigned long long)UINT_MAX - digit) / 10ULL)
         return false;
      value = value * 10ULL + digit;
   }
   if (value == 0 || value > (unsigned long long)UINT_MAX)
      return false;
   *seconds = (unsigned int)value;
   return true;
}

static bool write_json_string(FILE *output, const char *text) {
   const unsigned char *cursor;
   if (text == NULL)
      return fputs("null", output) != EOF;
   if (fputc('"', output) == EOF)
      return false;
   for (cursor = (const unsigned char *)text; *cursor != '\0'; cursor++) {
      const char *escape = NULL;
      switch (*cursor) {
         case '"': escape = "\\\""; break;
         case '\\': escape = "\\\\"; break;
         case '\b': escape = "\\b"; break;
         case '\f': escape = "\\f"; break;
         case '\n': escape = "\\n"; break;
         case '\r': escape = "\\r"; break;
         case '\t': escape = "\\t"; break;
         default: break;
      }
      if (escape != NULL) {
         if (fputs(escape, output) == EOF)
            return false;
      } else if (*cursor < 0x20 || *cursor == 0x7f) {
         if (fprintf(output, "\\u%04x", (unsigned int)*cursor) < 0)
            return false;
      } else if (fputc((int)*cursor, output) == EOF)
         return false;
   }
   return fputc('"', output) != EOF;
}

static bool write_field(FILE *output, const char *name, const char *value, bool first) {
   if (!first && fputc(',', output) == EOF)
      return false;
   return fprintf(output, "\"%s\":", name) >= 0 && write_json_string(output, value);
}

static bool write_category(FILE *output, const struct probe_category *category) {
   return fputc('{', output) != EOF
      && write_field(output, "key", category->key, true)
      && write_field(output, "desc", category->desc, false)
      && write_field(output, "info", category->info, false)
      && fputc('}', output) != EOF;
}

static bool write_option_value(FILE *output, const struct probe_value *entry) {
   return fputc('{', output) != EOF
      && write_field(output, "value", entry->value, true)
      && write_field(output, "label", entry->label, false)
      && fputc('}', output) != EOF;
}

static bool write_option(FILE *output, const struct probe_option *option) {
   size_t index;
   if (fputc('{', output) == EOF
         || !write_field(output, "key", option->key, true)
         || !write_field(output, "desc", option->desc, false)
         || !write_field(output, "descCategorized", option->desc_categorized, false)
         || !write_field(output, "info", option->info, false)
         || !write_field(output, "infoCategorized", option->info_categorized, false)
         || !write_field(output, "categoryKey", option->category_key, false)
         || !write_field(output, "default", option->default_value, false)
         || fputs(",\"values\":[", output) == EOF)
      return false;
   for (index = 0; index < option->value_count; index++) {
      if (index > 0 && fputc(',', output) == EOF)
         return false;
      if (!write_option_value(output, &option->values[index]))
         return false;
   }
   return fputs("]}", output) != EOF;
}

static bool write_document(FILE *output, const struct probe_capture *value) {
   size_t index;
   bool empty = value->option_count == 0;
   const char *callback = empty || value->callback == NULL ? "none" : value->callback;
   const char *phase = empty || value->phase == NULL ? "none" : value->phase;
   if (fputs("{\"schema\":\"nitropod.retroarch.core-options\",\"version\":1,"
             "\"metadata\":{\"extraction\":\"probe\",\"callback\":", output) == EOF
         || !write_json_string(output, callback)
         || fputs(",\"phase\":", output) == EOF
         || !write_json_string(output, phase)
         || fputs("},\"categories\":[", output) == EOF)
      return false;
   if (!empty) {
      for (index = 0; index < value->category_count; index++) {
         if (index > 0 && fputc(',', output) == EOF)
            return false;
         if (!write_category(output, &value->categories[index]))
            return false;
      }
   }
   if (fputs("],\"options\":[", output) == EOF)
      return false;
   if (!empty) {
      for (index = 0; index < value->option_count; index++) {
         if (index > 0 && fputc(',', output) == EOF)
            return false;
         if (!write_option(output, &value->options[index]))
            return false;
      }
   }
   return fputs("]}\n", output) != EOF && !ferror(output);
}

static void print_usage_error(const char *message) {
   fprintf(stderr, "nitropod-libretro-probe: %s\n", message);
}

static int parse_command_line(int argc, char **argv, struct command_line *result) {
   bool seen_allow_init = false;
   bool seen_timeout = false;
   bool seen_output = false;
   bool seen_content = false;
   int argument;
   memset(result, 0, sizeof *result);
   result->timeout_seconds = PROBE_DEFAULT_TIMEOUT;
   for (argument = 1; argument < argc; argument++) {
      const char *current = argv[argument];
      if (strcmp(current, "--allow-init") == 0) {
         if (seen_allow_init) {
            print_usage_error("--allow-init may be given only once");
            return 2;
         }
         seen_allow_init = true;
         result->allow_init = true;
      } else if (strcmp(current, "--timeout") == 0) {
         if (seen_timeout) {
            print_usage_error("--timeout may be given only once");
            return 2;
         }
         if (argument + 1 >= argc || argv[argument + 1][0] == '-') {
            print_usage_error("--timeout requires a value");
            return 2;
         }
         if (!parse_timeout(argv[++argument], &result->timeout_seconds)) {
            print_usage_error("--timeout must be a positive integer");
            return 2;
         }
         seen_timeout = true;
      } else if (strcmp(current, "--output") == 0) {
         if (seen_output) {
            print_usage_error("--output may be given only once");
            return 2;
         }
         if (argument + 1 >= argc || argv[argument + 1][0] == '-') {
            print_usage_error("--output requires a value");
            return 2;
         }
         result->output_path = argv[++argument];
         if (result->output_path[0] == '\0') {
            print_usage_error("--output requires a value");
            return 2;
         }
         seen_output = true;
      } else if (strcmp(current, "--content") == 0) {
         if (seen_content) {
            print_usage_error("--content may be given only once");
            return 2;
         }
         if (argument + 1 >= argc || argv[argument + 1][0] == '-') {
            print_usage_error("--content requires a value");
            return 2;
         }
         result->content_path = argv[++argument];
         if (result->content_path[0] == '\0') {
            print_usage_error("--content requires a value");
            return 2;
         }
         seen_content = true;
      } else if (current[0] == '-') {
         fprintf(stderr, "nitropod-libretro-probe: unknown option \"%s\"\n", current);
         return 2;
      } else if (result->core_path != NULL) {
         print_usage_error("unexpected extra argument");
         return 2;
      } else
         result->core_path = current;
   }
   if (result->core_path == NULL) {
      print_usage_error("missing core library path");
      return 2;
   }
   return 0;
}

static void discard_pending_output(struct pending_output *pending) {
   char *path = pending->temp_path;
   if (path == NULL)
      return;
   (void)unlink(path);
   atomic_store_explicit(&active_temp_path, NULL, memory_order_release);
   free(path);
   pending->temp_path = NULL;
}

static mode_t current_umask(void) {
   mode_t mask = umask(0);
   (void)umask(mask);
   return mask;
}

static bool validate_destination(const char *path, mode_t *mode, bool *present, const char *action) {
   struct stat metadata;
   if (lstat(path, &metadata) == 0) {
      if (!S_ISREG(metadata.st_mode)) {
         fprintf(stderr,
            "nitropod-libretro-probe: cannot %s output \"%s\": unsupported non-regular destination\n",
            action, path);
         return false;
      }
      *mode = (mode_t)(metadata.st_mode & 0777);
      *present = true;
      return true;
   }
   if (errno == ENOENT) {
      *present = false;
      return true;
   }
   fprintf(stderr, "nitropod-libretro-probe: cannot %s output \"%s\": %s\n",
      action, path, strerror(errno));
   return false;
}

static bool open_temp_output(const char *path, struct pending_output *pending, FILE **output) {
   static const char suffix[] = ".nitropod-probe.tmp.XXXXXX";
   const char *slash = strrchr(path, '/');
   size_t directory_length = slash == NULL ? 0 : (size_t)(slash - path + 1);
   char *template;
   sigset_t blocked, previous;
   bool present;
   int descriptor;
   int saved_errno;
   if (!validate_destination(path, &pending->mode, &present, "open"))
      return false;
   if (!present)
      pending->mode = (mode_t)(0666 & ~current_umask());
   template = malloc(directory_length + sizeof suffix);
   if (template == NULL) {
      fprintf(stderr, "nitropod-libretro-probe: cannot open output \"%s\": out of memory\n", path);
      return false;
   }
   memcpy(template, path, directory_length);
   memcpy(template + directory_length, suffix, sizeof suffix);
   sigemptyset(&blocked);
   sigaddset(&blocked, SIGALRM);
   if (sigprocmask(SIG_BLOCK, &blocked, &previous) != 0) {
      saved_errno = errno;
      fprintf(stderr, "nitropod-libretro-probe: cannot block timeout signal: %s\n",
         strerror(saved_errno));
      free(template);
      return false;
   }
   descriptor = mkstemp(template);
   if (descriptor < 0) {
      saved_errno = errno;
      (void)sigprocmask(SIG_SETMASK, &previous, NULL);
      fprintf(stderr, "nitropod-libretro-probe: cannot open output \"%s\": %s\n",
         path, strerror(saved_errno));
      free(template);
      return false;
   }
   pending->temp_path = template;
   pending->final_path = path;
   pending->is_file = true;
   atomic_store_explicit(&active_temp_path, template, memory_order_release);
   *output = fdopen(descriptor, "wb");
   if (*output == NULL) {
      saved_errno = errno;
      close(descriptor);
      (void)unlink(template);
      atomic_store_explicit(&active_temp_path, NULL, memory_order_release);
      (void)sigprocmask(SIG_SETMASK, &previous, NULL);
      fprintf(stderr, "nitropod-libretro-probe: cannot open output \"%s\": %s\n",
         path, strerror(saved_errno));
      free(template);
      pending->temp_path = NULL;
      return false;
   }
   if (sigprocmask(SIG_SETMASK, &previous, NULL) != 0) {
      saved_errno = errno;
      (void)fclose(*output);
      *output = NULL;
      (void)unlink(template);
      atomic_store_explicit(&active_temp_path, NULL, memory_order_release);
      fprintf(stderr, "nitropod-libretro-probe: cannot restore timeout signal: %s\n",
         strerror(saved_errno));
      free(template);
      pending->temp_path = NULL;
      return false;
   }
   return true;
}

static bool set_output_mode(const struct pending_output *pending) {
   int descriptor = open(pending->temp_path, O_RDONLY | O_NOFOLLOW);
   int error;
   if (descriptor < 0) {
      fprintf(stderr, "nitropod-libretro-probe: cannot set output permissions on \"%s\": %s\n",
         pending->final_path, strerror(errno));
      return false;
   }
   if (fchmod(descriptor, pending->mode) != 0) {
      error = errno;
      close(descriptor);
      fprintf(stderr, "nitropod-libretro-probe: cannot set output permissions on \"%s\": %s\n",
         pending->final_path, strerror(error));
      return false;
   }
   close(descriptor);
   return true;
}

static bool prepare_output(const struct command_line *options, int *saved_stdout,
      const struct probe_capture *value, struct pending_output *pending) {
   FILE *output;
   int flush_status;
   int close_status;
   pending->is_file = options->output_path != NULL;
   if (pending->is_file) {
      if (!open_temp_output(options->output_path, pending, &output))
         return false;
   } else {
      output = fdopen(*saved_stdout, "w");
      if (output == NULL) {
         fprintf(stderr, "nitropod-libretro-probe: cannot open stdout output: %s\n", strerror(errno));
         close(*saved_stdout);
         *saved_stdout = -1;
         return false;
      }
      *saved_stdout = -1;
   }
   if (!write_document(output, value)) {
      fprintf(stderr, "nitropod-libretro-probe: cannot write probe output\n");
      (void)fflush(output);
      (void)fclose(output);
      if (pending->is_file)
         discard_pending_output(pending);
      return false;
   }
   flush_status = fflush(output);
   close_status = fclose(output);
   if (flush_status != 0 || close_status != 0) {
      fprintf(stderr, "nitropod-libretro-probe: cannot flush probe output\n");
      if (pending->is_file)
         discard_pending_output(pending);
      return false;
   }
   return true;
}

static bool teardown_library(void **library, const char *core_path) {
   bool okay = true;
   if (*library != NULL) {
      int status;
      const char *error;
      status = dlclose(*library);
      *library = NULL;
      (void)alarm(0);
      if (status != 0) {
         error = dlerror();
         fprintf(stderr, "nitropod-libretro-probe: cannot unload \"%s\": %s\n",
            core_path, error != NULL ? error : "unknown error");
         okay = false;
      }
   } else
      (void)alarm(0);
   return okay;
}

static bool prepare_stdout(bool use_stdout, int *saved_stdout) {
   if (use_stdout) {
      *saved_stdout = dup(STDOUT_FILENO);
      if (*saved_stdout < 0) {
         fprintf(stderr, "nitropod-libretro-probe: cannot save stdout: %s\n", strerror(errno));
         return false;
      }
   }
   if (dup2(STDERR_FILENO, STDOUT_FILENO) < 0) {
      fprintf(stderr, "nitropod-libretro-probe: cannot redirect stdout: %s\n", strerror(errno));
      if (*saved_stdout >= 0)
         close(*saved_stdout);
      return false;
   }
   return true;
}

int main(int argc, char **argv) {
   struct command_line options;
   struct sigaction action;
   struct pending_output pending;
   int saved_stdout = -1;
   void *library = NULL;
   retro_set_environment_fn set_environment = NULL;
   retro_lifecycle_fn initialize = NULL;
   retro_lifecycle_fn deinitialize = NULL;
   int exit_code = 1;
   bool teardown_done = false;
   if (parse_command_line(argc, argv, &options) != 0)
      return 2;
   content_enabled = options.content_path != NULL;
   memset(&pending, 0, sizeof pending);
   memset(&action, 0, sizeof action);
   action.sa_handler = timeout_handler;
   sigemptyset(&action.sa_mask);
   if (sigaction(SIGALRM, &action, NULL) != 0) {
      fprintf(stderr, "nitropod-libretro-probe: cannot install timeout handler: %s\n", strerror(errno));
      return 1;
   }
   if (content_enabled && !create_temp_directory())
      return 1;
   if (!prepare_stdout(options.output_path == NULL, &saved_stdout)) {
      discard_temp_directory();
      return 1;
   }
   (void)alarm(options.timeout_seconds);
   library = dlopen(options.core_path, RTLD_LAZY | RTLD_LOCAL);
   if (library == NULL) {
      const char *error = dlerror();
      fprintf(stderr, "nitropod-libretro-probe: cannot load \"%s\": %s\n",
         options.core_path, error != NULL ? error : "unknown error");
      goto cleanup;
   }
   load_symbol(library, "retro_set_environment", &set_environment, sizeof set_environment);
   if (set_environment == NULL) {
      fprintf(stderr, "nitropod-libretro-probe: missing retro_set_environment in \"%s\"\n",
         options.core_path);
      goto cleanup;
   }
   active_phase = "retro_set_environment";
   set_environment(probe_environment);
   if (content_enabled) {
      if (!capture_failed && !run_content_phase(library, &options)) {
         if (capture_failed)
            fprintf(stderr, "nitropod-libretro-probe: %s\n", failure_detail);
         goto cleanup;
      }
   } else if (!capture_failed && capture.option_count == 0 && options.allow_init) {
      load_symbol(library, "retro_init", &initialize, sizeof initialize);
      if (initialize != NULL) {
         active_phase = "retro_init";
         register_optional_callbacks(library);
         initialize();
         load_symbol(library, "retro_deinit", &deinitialize, sizeof deinitialize);
         if (deinitialize != NULL)
            deinitialize();
      }
   }
   if (capture_failed) {
      fprintf(stderr, "nitropod-libretro-probe: %s\n", failure_detail);
      goto cleanup;
   }
   if (!prepare_output(&options, &saved_stdout, &capture, &pending))
      goto cleanup;
   if (!teardown_library(&library, options.core_path)) {
      teardown_done = true;
      discard_pending_output(&pending);
      goto cleanup;
   }
   teardown_done = true;
   if (pending.is_file) {
      bool present;
      mode_t mode = pending.mode;
      if (!validate_destination(pending.final_path, &mode, &present, "publish")) {
         discard_pending_output(&pending);
         goto cleanup;
      }
      if (present)
         pending.mode = mode;
      if (!set_output_mode(&pending)) {
         discard_pending_output(&pending);
         goto cleanup;
      }
      if (rename(pending.temp_path, pending.final_path) != 0) {
         fprintf(stderr, "nitropod-libretro-probe: cannot publish output \"%s\": %s\n",
            pending.final_path, strerror(errno));
         discard_pending_output(&pending);
         goto cleanup;
      }
      atomic_store_explicit(&active_temp_path, NULL, memory_order_release);
      free(pending.temp_path);
      pending.temp_path = NULL;
   }
   exit_code = 0;
cleanup:
   if (!teardown_done) {
      if (library != NULL)
         (void)teardown_library(&library, options.core_path);
      else
         (void)alarm(0);
   }
   if (pending.temp_path != NULL)
      discard_pending_output(&pending);
   if (saved_stdout >= 0)
      close(saved_stdout);
   clear_capture(&capture);
   discard_temp_directory();
   return exit_code;
}
