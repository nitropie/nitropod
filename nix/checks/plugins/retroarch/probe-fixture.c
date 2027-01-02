#define _POSIX_C_SOURCE 200809L

#include <dirent.h>
#include <fcntl.h>
#include <math.h>
#include <signal.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#ifndef PROBE_FIXTURE_KIND
#error "PROBE_FIXTURE_KIND must be defined"
#endif

#define FIXTURE_V2_INTL 1
#define FIXTURE_V2 2
#define FIXTURE_V1_INTL 3
#define FIXTURE_V1 4
#define FIXTURE_VARIABLES 5
#define FIXTURE_ENV_CONTRACT 6
#define FIXTURE_ZERO 7
#define FIXTURE_ZERO_CALLBACK 8
#define FIXTURE_INIT_ONLY 9
#define FIXTURE_SKIP_INIT 10
#define FIXTURE_INIT_PARTIAL 11
#define FIXTURE_NOISY 12
#define FIXTURE_NO_SYMBOL 13
#define FIXTURE_CRASH_CTOR 14
#define FIXTURE_CRASH_SETENV 15
#define FIXTURE_ABORT_SETENV 16
#define FIXTURE_HANG_CTOR 17
#define FIXTURE_HANG_SETENV 18
#define FIXTURE_HANG_INIT 19
#define FIXTURE_HANG_DEINIT 20
#define FIXTURE_STACK_LIFETIME 21
#define FIXTURE_INVALID_UTF8_V1 22
#define FIXTURE_INVALID_UTF8_V2 23
#define FIXTURE_INVALID_UTF8_LEGACY 24
#define FIXTURE_HANG_DESTRUCTOR 25
#define FIXTURE_PADDED_V1 26
#define FIXTURE_PADDED_V2 27
#define FIXTURE_EMPTY_DEFAULT 28
#define FIXTURE_ALL_EMPTY_VALUES 29
#define FIXTURE_DEFAULT_MISSING 30
#define FIXTURE_LIBM_ONLY 31
#define FIXTURE_LOAD_OPTIONS 32
#define FIXTURE_LOAD_FULLPATH 33
#define FIXTURE_LOAD_ENV 34
#define FIXTURE_LOAD_FAILURE 35
#define FIXTURE_HANG_LOAD 36
#define FIXTURE_LOAD_MISSING 37

#define RETRO_NUM_CORE_OPTION_VALUES_MAX 128

enum
{
   RETRO_LANGUAGE_ENGLISH = 0
};

enum
{
   RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY = 9,
   RETRO_ENVIRONMENT_SET_PIXEL_FORMAT = 10,
   RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS = 11,
   RETRO_ENVIRONMENT_SET_VARIABLES = 16,
   RETRO_ENVIRONMENT_GET_LOG_INTERFACE = 27,
   RETRO_ENVIRONMENT_GET_CORE_ASSETS_DIRECTORY = 30,
   RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY = 31,
   RETRO_ENVIRONMENT_SET_CONTROLLER_INFO = 35,
   RETRO_ENVIRONMENT_SET_MEMORY_MAPS = 36,
   RETRO_ENVIRONMENT_GET_LANGUAGE = 39,
   RETRO_ENVIRONMENT_SET_SUPPORT_ACHIEVEMENTS = 42,
   RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION = 52,
   RETRO_ENVIRONMENT_SET_CORE_OPTIONS = 53,
   RETRO_ENVIRONMENT_SET_CORE_OPTIONS_INTL = 54,
   RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2 = 67,
   RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL = 68,
   RETRO_ENVIRONMENT_EXPERIMENTAL = 0x10000
};

enum retro_pixel_format
{
   RETRO_PIXEL_FORMAT_0RGB1555 = 0,
   RETRO_PIXEL_FORMAT_XRGB8888 = 1,
   RETRO_PIXEL_FORMAT_RGB565 = 2
};

enum retro_log_level
{
   RETRO_LOG_DEBUG = 0,
   RETRO_LOG_INFO = 1,
   RETRO_LOG_WARN = 2,
   RETRO_LOG_ERROR = 3
};

typedef bool ( *retro_environment_t )( unsigned cmd, void *data );
typedef void ( *retro_video_refresh_t )( const void *data, unsigned width, unsigned height, size_t pitch );
typedef void ( *retro_audio_sample_t )( int16_t left, int16_t right );
typedef size_t ( *retro_audio_sample_batch_t )( const int16_t *data, size_t frames );
typedef void ( *retro_input_poll_t )( void );
typedef int16_t ( *retro_input_state_t )( unsigned port, unsigned device, unsigned index, unsigned id );
typedef void ( *retro_log_printf_t )( enum retro_log_level level, const char *fmt, ... );

struct retro_log_callback
{
   retro_log_printf_t log;
};

struct retro_variable
{
   const char *key;
   const char *value;
};

struct retro_core_option_value
{
   const char *value;
   const char *label;
};

struct retro_core_option_definition
{
   const char *key;
   const char *desc;
   const char *info;
   struct retro_core_option_value values[RETRO_NUM_CORE_OPTION_VALUES_MAX];
   const char *default_value;
};

struct retro_core_option_v2_category
{
   const char *key;
   const char *desc;
   const char *info;
};

struct retro_core_option_v2_definition
{
   const char *key;
   const char *desc;
   const char *desc_categorized;
   const char *info;
   const char *info_categorized;
   const char *category_key;
   struct retro_core_option_value values[RETRO_NUM_CORE_OPTION_VALUES_MAX];
   const char *default_value;
};

struct retro_core_options_v2
{
   struct retro_core_option_v2_category *categories;
   struct retro_core_option_v2_definition *definitions;
};

struct retro_core_options_intl
{
   struct retro_core_option_definition *us;
   struct retro_core_option_definition *local;
};

struct retro_core_options_v2_intl
{
   struct retro_core_options_v2 *us;
   struct retro_core_options_v2 *local;
};

struct retro_system_info
{
   const char *library_name;
   const char *library_version;
   const char *valid_extensions;
   bool need_fullpath;
   bool block_extract;
};

struct retro_game_info
{
   const char *path;
   const void *data;
   size_t size;
   const char *meta;
};

#if PROBE_FIXTURE_KIND == FIXTURE_INIT_ONLY || PROBE_FIXTURE_KIND == FIXTURE_INIT_PARTIAL || \
    PROBE_FIXTURE_KIND == FIXTURE_LOAD_OPTIONS || PROBE_FIXTURE_KIND == FIXTURE_LOAD_FULLPATH || \
    PROBE_FIXTURE_KIND == FIXTURE_LOAD_ENV || PROBE_FIXTURE_KIND == FIXTURE_LOAD_FAILURE || \
    PROBE_FIXTURE_KIND == FIXTURE_HANG_LOAD || PROBE_FIXTURE_KIND == FIXTURE_LOAD_MISSING
static void append_marker( const char *text )
{
   const char *path = getenv( "PROBE_FIXTURE_MARKER" );
   int descriptor;
   size_t length;

   if( path == NULL || path[0] == '\0' )
      return;
   descriptor = open( path, O_WRONLY | O_CREAT | O_APPEND, 0600 );
   if( descriptor < 0 )
      abort( );
   length = strlen( text );
   if( write( descriptor, text, length ) != (ssize_t)length )
   {
      close( descriptor );
      abort( );
   }
   close( descriptor );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_V2_INTL
static struct retro_core_option_v2_category v2i_categories[] = {
   { "video",
      "Video \"display\" \\ path\nline\001",
      "Video info\ttab\037 end café ✓" },
   { "audio", "", NULL },
   { "misc", NULL, "Only info ✓" },
   { NULL, NULL, NULL }
};

static struct retro_core_option_v2_category v2i_local_categories[] = {
   { "local_category", "LOCAL CATEGORY", "LOCAL INFO" },
   { NULL, NULL, NULL }
};

static struct retro_core_option_v2_definition v2i_definitions[] = {
   {
      "video_driver",
      "Video driver \"quoted\"\\path\nnext\ttab\rreturn\bback\fform\001\037 end",
      "Categorized video driver ✓ café 日本語 🎮",
      "Video info baseline",
      "Categorized info with \"quotes\" and \\ backslash and \002 control",
      "video",
      {
         { "gl", "OpenGL" },
         { "vk", "Vulkan \"quoted\" \\path\nline" },
         { "special", "quote\"slash\\tab\tctrl\001 utf8 café ✓ 日本語 🎮" }
      },
      "special"
   },
   {
      "audio_latency",
      "Raw desc fallback",
      NULL,
      NULL,
      "",
      "audio",
      {
         { "low", NULL },
         { "high", "High \"label\"" }
      },
      NULL
   },
   {
      "no_category",
      "Uncategorized label",
      "Ignored categorized label",
      "Uncat info",
      "Ignored uncat info",
      NULL,
      {
         { "auto", "Auto" },
         { "manual", NULL }
      },
      "auto"
   },
   {
      NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL
   }
};

static struct retro_core_option_v2_definition v2i_local_definitions[] = {
   {
      "local_only", "LOCAL OPTION", "LOCAL CAT", "LOCAL INFO", "LOCAL CAT INFO",
      "local_category", { { "local_value", "LOCAL LABEL" } }, "local_value"
   },
   { NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   static struct retro_core_options_v2 us = {
      v2i_categories, v2i_definitions
   };
   static struct retro_core_options_v2 local = {
      v2i_local_categories, v2i_local_definitions
   };
   struct retro_core_options_v2_intl intl = { &us, &local };

   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL, &intl ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_V2
static struct retro_core_option_v2_category v2_categories[] = {
   { "sound", "Sound description", NULL },
   { NULL, NULL, NULL }
};

static struct retro_core_option_v2_definition v2_definitions[] = {
   {
      "sample_rate", "Sample rate", NULL, "Sample rate info", "", "sound",
      { { "44100", "44.1 kHz" }, { "48000", "48 kHz" } }, "48000"
   },
   {
      NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL
   }
};

void retro_set_environment( retro_environment_t environment )
{
   static struct retro_core_options_v2 options = {
      v2_categories, v2_definitions
   };

   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2, &options ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_V1_INTL
static struct retro_core_option_definition v1i_us[] = {
   {
      "cpu_cores", "CPU cores \"main\"\\s", "Core count\ninfo",
      { { "1", NULL }, { "2", "Two cores ✓" } }, NULL
   },
   {
      "region", "Region", NULL,
      { { "ntsc", "NTSC" }, { "pal", "PAL" } }, "ntsc"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

static struct retro_core_option_definition v1i_local[] = {
   {
      "local_decoy", "LOCAL DECOY", "LOCAL INFO",
      { { "local_value", "LOCAL LABEL" } }, "local_value"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   struct retro_core_options_intl intl = { v1i_us, v1i_local };

   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_INTL, &intl ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_V1
static struct retro_core_option_definition v1_definitions[] = {
   {
      "v1_option", "V1 desc", "",
      { { "alpha", "Alpha" }, { "beta", NULL } }, NULL
   },
   {
      "v1_second", NULL, "Second info",
      { { "only", "Only" } }, "only"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, v1_definitions ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_VARIABLES
static struct retro_variable variables[] = {
   { "legacy_mode", "Legacy mode; fast|accurate|compat" },
   { "legacy_region", "Region; NTSC|PAL" },
   { NULL, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_VARIABLES, variables ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_ENV_CONTRACT
#define FIXTURE_CONTRACT_OPTION_KEY "env_contract"

static struct retro_core_option_v2_definition contract_definitions[] = {
   {
      "env_contract", "Contract passed", NULL, "Environment contract info", NULL,
      NULL, { { "yes", "Yes" } }, "yes"
   },
   { NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   static struct retro_core_options_v2 options = { NULL, contract_definitions };
   unsigned int version = 0;
   unsigned int language = 99;
   struct retro_log_callback log_callback = { NULL };
   enum retro_pixel_format format = RETRO_PIXEL_FORMAT_RGB565;
   const char *directory = NULL;
   static const unsigned int rejected[] = {
      RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY, RETRO_ENVIRONMENT_SET_PIXEL_FORMAT,
      RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS,
      RETRO_ENVIRONMENT_GET_CORE_ASSETS_DIRECTORY,
      RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY,
      RETRO_ENVIRONMENT_SET_CONTROLLER_INFO,
      RETRO_ENVIRONMENT_SET_MEMORY_MAPS,
      RETRO_ENVIRONMENT_SET_MEMORY_MAPS | RETRO_ENVIRONMENT_EXPERIMENTAL,
      RETRO_ENVIRONMENT_SET_SUPPORT_ACHIEVEMENTS,
      RETRO_ENVIRONMENT_SET_SUPPORT_ACHIEVEMENTS | RETRO_ENVIRONMENT_EXPERIMENTAL,
      0, 15, 17, 69, 126, 0xffff
   };
   size_t index;

   if( environment == NULL )
      abort( );
   if( !environment( RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION, &version ) || version != 2 )
      abort( );
   if( !environment( RETRO_ENVIRONMENT_GET_LANGUAGE, &language ) ||
       language != RETRO_LANGUAGE_ENGLISH )
      abort( );
   if( !environment( RETRO_ENVIRONMENT_GET_LOG_INTERFACE, &log_callback ) ||
       log_callback.log == NULL )
      abort( );
   log_callback.log( RETRO_LOG_INFO, "fixture log %s %d", "call", 7 );
   for( index = 0; index < sizeof( rejected ) / sizeof( rejected[0] ); index++ )
   {
      if( environment( rejected[index], NULL ) )
         abort( );
   }
   if( environment( RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, &format ) ||
       environment( RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY, &directory ) )
      abort( );
   if( !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2, &options ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_ZERO
void retro_set_environment( retro_environment_t environment )
{
   (void)environment;
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_ZERO_CALLBACK
static struct retro_core_options_v2 empty_options = { NULL, NULL };

void retro_set_environment( retro_environment_t environment )
{
   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2, &empty_options ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_SKIP_INIT
static struct retro_core_option_v2_definition skip_definitions[] = {
   {
      "already", "Already declared", NULL, NULL, NULL, NULL,
      { { "one", "One" } }, "one"
   },
   { NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   static struct retro_core_options_v2 options = { NULL, skip_definitions };
   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2, &options ) )
      abort( );
}

void retro_set_video_refresh( retro_video_refresh_t callback )
{
   (void)callback;
   abort( );
}

void retro_set_audio_sample( retro_audio_sample_t callback )
{
   (void)callback;
   abort( );
}

void retro_set_audio_sample_batch( retro_audio_sample_batch_t callback )
{
   (void)callback;
   abort( );
}

void retro_set_input_poll( retro_input_poll_t callback )
{
   (void)callback;
   abort( );
}

void retro_set_input_state( retro_input_state_t callback )
{
   (void)callback;
   abort( );
}

void retro_init( void )
{
   abort( );
}

void retro_deinit( void )
{
   abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_INIT_ONLY
static retro_environment_t init_environment;
static retro_video_refresh_t init_video;
static retro_audio_sample_t init_audio;
static retro_audio_sample_batch_t init_batch;
static retro_input_poll_t init_poll;
static retro_input_state_t init_state;

static struct retro_core_option_v2_category init_categories[] = {
   { "init_category", "Init category", NULL },
   { NULL, NULL, NULL }
};

static struct retro_core_option_v2_definition init_definitions[] = {
   {
      "init_option", "Init option", NULL, "Init info", NULL, "init_category",
      { { "enabled", "Enabled" }, { "disabled", "Disabled" } }, "enabled"
   },
   { NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

static struct retro_core_options_v2 init_v2 = { init_categories, init_definitions };
static struct retro_core_options_v2_intl init_intl = { &init_v2, NULL };

void retro_set_environment( retro_environment_t environment )
{
   init_environment = environment;
}

void retro_set_video_refresh( retro_video_refresh_t callback )
{
   init_video = callback;
}

void retro_set_audio_sample( retro_audio_sample_t callback )
{
   init_audio = callback;
}

void retro_set_audio_sample_batch( retro_audio_sample_batch_t callback )
{
   init_batch = callback;
}

void retro_set_input_poll( retro_input_poll_t callback )
{
   init_poll = callback;
}

void retro_set_input_state( retro_input_state_t callback )
{
   init_state = callback;
}

void retro_init( void )
{
   static const int16_t samples[2] = { 1, 2 };

   if( init_video == NULL || init_audio == NULL || init_batch == NULL ||
       init_poll == NULL || init_state == NULL )
      abort( );
   init_video( NULL, 320, 240, 640 );
   init_audio( 1, -1 );
   if( init_batch( samples, 2 ) != 2 )
      abort( );
   init_poll( );
   if( init_state( 0, 1, 0, 0 ) != 0 )
      abort( );
   append_marker( "init\n" );
   if( init_environment == NULL ||
       !init_environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL, &init_intl ) )
      abort( );
}

void retro_deinit( void )
{
   append_marker( "deinit\n" );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_INIT_PARTIAL
static retro_environment_t partial_environment;
static retro_input_state_t partial_state;

static struct retro_core_option_definition partial_definitions[] = {
   {
      "partial_option", "Partial option", NULL,
      { { "ok", "OK" } }, "ok"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   partial_environment = environment;
}

void retro_set_input_state( retro_input_state_t callback )
{
   partial_state = callback;
}

void retro_init( void )
{
   if( partial_state == NULL || partial_state( 0, 1, 0, 0 ) != 0 )
      abort( );
   append_marker( "partial_init\n" );
   if( partial_environment == NULL ||
       !partial_environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, partial_definitions ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_NOISY
__attribute__( ( constructor ) ) static void noisy_constructor( void )
{
   printf( "constructor stdout noise\n" );
   fflush( stdout );
}

static struct retro_core_option_definition noisy_definitions[] = {
   {
      "noisy_option", "Noisy option", NULL,
      { { "clean", "Clean" } }, "clean"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   printf( "environment stdout noise {\"fake\":true}\n" );
   fflush( stdout );
   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, noisy_definitions ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_NO_SYMBOL
int probe_fixture_marker_symbol( void )
{
   return 0;
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_CRASH_CTOR
__attribute__( ( constructor ) ) static void crashing_constructor( void )
{
   abort( );
}

void retro_set_environment( retro_environment_t environment )
{
   (void)environment;
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_CRASH_SETENV
void retro_set_environment( retro_environment_t environment )
{
   (void)environment;
   raise( SIGSEGV );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_ABORT_SETENV
void retro_set_environment( retro_environment_t environment )
{
   (void)environment;
   abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_HANG_CTOR
__attribute__( ( constructor ) ) static void hanging_constructor( void )
{
   for( ;; )
      pause( );
}

void retro_set_environment( retro_environment_t environment )
{
   (void)environment;
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_HANG_SETENV
void retro_set_environment( retro_environment_t environment )
{
   (void)environment;
   for( ;; )
      pause( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_HANG_INIT
void retro_set_environment( retro_environment_t environment )
{
   (void)environment;
}

void retro_set_video_refresh( retro_video_refresh_t callback )
{
   (void)callback;
}

void retro_init( void )
{
   for( ;; )
      pause( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_HANG_DEINIT
void retro_set_environment( retro_environment_t environment )
{
   (void)environment;
}

void retro_init( void )
{
}

void retro_deinit( void )
{
   for( ;; )
      pause( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_STACK_LIFETIME
void retro_set_environment( retro_environment_t environment )
{
   char category_key[32];
   char category_desc[64];
   char option_key[32];
   char option_desc[64];
   char option_info[64];
   char value_one[32];
   char value_two[32];
   char value_label[64];
   struct retro_core_option_v2_category categories[2];
   struct retro_core_option_v2_definition definitions[2];
   struct retro_core_options_v2 options;
   struct retro_core_options_v2_intl intl;

   snprintf( category_key, sizeof category_key, "lifetime_cat" );
   snprintf( category_desc, sizeof category_desc, "Lifetime category" );
   snprintf( option_key, sizeof option_key, "lifetime_option" );
   snprintf( option_desc, sizeof option_desc, "Lifetime desc" );
   snprintf( option_info, sizeof option_info, "Lifetime info" );
   snprintf( value_one, sizeof value_one, "first" );
   snprintf( value_two, sizeof value_two, "second" );
   snprintf( value_label, sizeof value_label, "Second label" );
   memset( categories, 0, sizeof categories );
   memset( definitions, 0, sizeof definitions );
   categories[0].key = category_key;
   categories[0].desc = category_desc;
   definitions[0].key = option_key;
   definitions[0].desc = option_desc;
   definitions[0].info = option_info;
   definitions[0].category_key = category_key;
   definitions[0].values[0].value = value_one;
   definitions[0].values[1].value = value_two;
   definitions[0].values[1].label = value_label;
   definitions[0].default_value = value_one;
   options.categories = categories;
   options.definitions = definitions;
   intl.us = &options;
   intl.local = NULL;

   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL, &intl ) )
      abort( );
   memset( category_key, 'X', sizeof category_key - 1 );
   memset( category_desc, 'X', sizeof category_desc - 1 );
   memset( option_key, 'X', sizeof option_key - 1 );
   memset( option_desc, 'X', sizeof option_desc - 1 );
   memset( option_info, 'X', sizeof option_info - 1 );
   memset( value_one, 'X', sizeof value_one - 1 );
   memset( value_two, 'X', sizeof value_two - 1 );
   memset( value_label, 'X', sizeof value_label - 1 );
   memset( categories, 0, sizeof categories );
   memset( definitions, 0, sizeof definitions );
   memset( &options, 0, sizeof options );
   memset( &intl, 0, sizeof intl );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_INVALID_UTF8_V1
static struct retro_core_option_definition invalid_v1_definitions[] = {
   {
      "invalid_v1", "Bad UTF-8 \xC3\x28", NULL,
      { { "ok", "OK" } }, "ok"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment != NULL )
      (void)environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, invalid_v1_definitions );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_INVALID_UTF8_V2
static struct retro_core_option_v2_definition invalid_v2_definitions[] = {
   {
      "invalid_v2", "Valid desc", "Bad UTF-8 \xE2\x82", "Valid info", NULL,
      NULL, { { "ok", "OK" } }, "ok"
   },
   { NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

static struct retro_core_options_v2 invalid_v2_options = {
   NULL, invalid_v2_definitions
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment != NULL )
      (void)environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2, &invalid_v2_options );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_INVALID_UTF8_LEGACY
static struct retro_variable invalid_variables[] = {
   { "invalid_legacy", "Legacy \xE2\x82; fast|slow" },
   { NULL, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment != NULL )
      (void)environment( RETRO_ENVIRONMENT_SET_VARIABLES, invalid_variables );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_HANG_DESTRUCTOR
__attribute__( ( destructor ) ) static void hanging_destructor( void )
{
   (void)sleep( 10 );
}

static struct retro_core_option_definition teardown_definitions[] = {
   {
      "teardown_option", "Teardown option", NULL,
      { { "ok", "OK" } }, "ok"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, teardown_definitions ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_PADDED_V1
static struct retro_core_option_definition padded_v1_definitions[] = {
   {
      "padded_v1", "Padded v1", "Padded v1 info",
      { { "low", "Low" }, { "", NULL }, { "high", NULL }, { "", NULL }, { "", NULL } }, "high"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, padded_v1_definitions ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_PADDED_V2
static struct retro_core_option_v2_definition padded_v2_definitions[] = {
   {
      "padded_v2", "Padded v2", NULL, "Padded v2 info", NULL, NULL,
      { { "off", "Off" }, { "on", "On" }, { "", NULL }, { "", NULL } }, "on"
   },
   {
      "clean_v2", "Clean v2", NULL, NULL, NULL, NULL,
      { { "a", NULL }, { "b", NULL } }, "a"
   },
   { NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

static struct retro_core_options_v2 padded_v2_options = {
   NULL, padded_v2_definitions
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2, &padded_v2_options ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_EMPTY_DEFAULT
static struct retro_core_option_definition empty_default_definitions[] = {
   {
      "empty_default", "Empty default", NULL,
      { { "a", NULL }, { "b", NULL } }, ""
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment != NULL )
      (void)environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, empty_default_definitions );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_ALL_EMPTY_VALUES
static struct retro_core_option_v2_definition all_empty_definitions[] = {
   {
      "all_empty", "All empty", NULL, NULL, NULL, NULL,
      { { "", NULL }, { "", NULL } }, "a"
   },
   { NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

static struct retro_core_options_v2 all_empty_options = {
   NULL, all_empty_definitions
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment != NULL )
      (void)environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2, &all_empty_options );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_DEFAULT_MISSING
static struct retro_core_option_definition default_missing_definitions[] = {
   {
      "default_missing", "Default missing", NULL,
      { { "", NULL }, { "a", NULL }, { "b", NULL } }, "c"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   if( environment != NULL )
      (void)environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, default_missing_definitions );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_LIBM_ONLY
static struct retro_core_option_definition libm_only_definitions[] = {
   {
      "libm_only", "Libm only", NULL,
      { { "off", NULL }, { "on", NULL } }, "off"
   },
   { NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

void retro_set_environment( retro_environment_t environment )
{
   volatile long double input = 100.0L;
   long double result = log10l( input );

   if( result < 1.9L || result > 2.1L || environment == NULL ||
       !environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS, libm_only_definitions ) )
      abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_LOAD_OPTIONS || PROBE_FIXTURE_KIND == FIXTURE_LOAD_FULLPATH || \
    PROBE_FIXTURE_KIND == FIXTURE_LOAD_ENV || PROBE_FIXTURE_KIND == FIXTURE_LOAD_FAILURE || \
    PROBE_FIXTURE_KIND == FIXTURE_HANG_LOAD || PROBE_FIXTURE_KIND == FIXTURE_LOAD_MISSING
static retro_environment_t load_environment;
static retro_video_refresh_t load_video;
static retro_audio_sample_t load_audio;
static retro_audio_sample_batch_t load_batch;
static retro_input_poll_t load_poll;
static retro_input_state_t load_state;

void retro_set_environment( retro_environment_t environment )
{
   load_environment = environment;
}

void retro_set_video_refresh( retro_video_refresh_t callback )
{
   load_video = callback;
}

void retro_set_audio_sample( retro_audio_sample_t callback )
{
   load_audio = callback;
}

void retro_set_audio_sample_batch( retro_audio_sample_batch_t callback )
{
   load_batch = callback;
}

void retro_set_input_poll( retro_input_poll_t callback )
{
   load_poll = callback;
}

void retro_set_input_state( retro_input_state_t callback )
{
   load_state = callback;
}

static bool load_frontend_ready( void )
{
   return load_environment != NULL && load_video != NULL &&
      load_audio != NULL && load_batch != NULL &&
      load_poll != NULL && load_state != NULL;
}

static void load_exercise_callbacks( void )
{
   static const int16_t samples[2] = { 1, -1 };

   load_video( NULL, 320, 240, 640 );
   load_audio( 1, -1 );
   if( load_batch( samples, 2 ) != 2 )
      abort( );
   load_poll( );
   if( load_state( 0, 1, 0, 0 ) != 0 )
      abort( );
}

void retro_run( void )
{
   abort( );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_LOAD_OPTIONS
static struct retro_core_option_v2_definition load_definitions[] = {
   {
      "load_option", "Load option", NULL, "Load info", NULL, NULL,
      { { "off", "Off" }, { "on", "On" } }, "on"
   },
   { NULL, NULL, NULL, NULL, NULL, NULL, { { NULL, NULL } }, NULL }
};

static struct retro_core_options_v2 load_options = { NULL, load_definitions };

static void verify_content_matches_file( const struct retro_game_info *info )
{
   char buffer[64];
   int descriptor;
   ssize_t got;
   size_t total = 0;

   if( info == NULL || info->path == NULL || info->data == NULL ||
       info->size == 0 || info->size > sizeof buffer )
      abort( );
   descriptor = open( info->path, O_RDONLY );
   if( descriptor < 0 )
      abort( );
   while( total < info->size )
   {
      got = read( descriptor, buffer + total, info->size - total );
      if( got <= 0 )
      {
         close( descriptor );
         abort( );
      }
      total += (size_t)got;
   }
   if( read( descriptor, buffer, 1 ) != 0 )
   {
      close( descriptor );
      abort( );
   }
   close( descriptor );
   if( memcmp( buffer, info->data, info->size ) != 0 )
      abort( );
}

void retro_init( void )
{
   if( !load_frontend_ready( ) )
      abort( );
   load_exercise_callbacks( );
   append_marker( "init\n" );
}

void retro_get_system_info( struct retro_system_info *info )
{
   if( info == NULL )
      abort( );
   info->library_name = "load-options";
   info->library_version = "1";
   info->valid_extensions = "bin";
   info->need_fullpath = false;
   info->block_extract = false;
}

bool retro_load_game( const struct retro_game_info *info )
{
   if( !load_frontend_ready( ) )
      abort( );
   verify_content_matches_file( info );
   if( !load_environment( RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2, &load_options ) )
      abort( );
   append_marker( "load\n" );
   return true;
}

void retro_unload_game( void )
{
   append_marker( "unload\n" );
}

void retro_deinit( void )
{
   append_marker( "deinit\n" );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_LOAD_FULLPATH
void retro_init( void )
{
   if( !load_frontend_ready( ) )
      abort( );
   load_exercise_callbacks( );
   append_marker( "init\n" );
}

void retro_get_system_info( struct retro_system_info *info )
{
   if( info == NULL )
      abort( );
   info->library_name = "load-fullpath";
   info->library_version = "1";
   info->valid_extensions = "bin";
   info->need_fullpath = true;
   info->block_extract = false;
}

bool retro_load_game( const struct retro_game_info *info )
{
   const char *expected_path = getenv( "PROBE_FIXTURE_CONTENT" );
   int descriptor;

   if( !load_frontend_ready( ) )
      abort( );
   if( info == NULL || info->path == NULL || expected_path == NULL ||
       strcmp( info->path, expected_path ) != 0 ||
       info->data != NULL || info->size != 0 )
      abort( );
   descriptor = open( info->path, O_RDONLY );
   if( descriptor < 0 )
      abort( );
   close( descriptor );
   append_marker( "load\n" );
   return true;
}

void retro_unload_game( void )
{
   append_marker( "unload\n" );
}

void retro_deinit( void )
{
   append_marker( "deinit\n" );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_LOAD_ENV
static void expect_empty_directory( const char *path )
{
   DIR *directory;
   struct dirent *entry;
   struct stat metadata;

   if( path == NULL || path[0] == '\0' )
      abort( );
   if( stat( path, &metadata ) != 0 || !S_ISDIR( metadata.st_mode ) )
      abort( );
   directory = opendir( path );
   if( directory == NULL )
      abort( );
   while( ( entry = readdir( directory ) ) != NULL )
   {
      if( strcmp( entry->d_name, "." ) != 0 && strcmp( entry->d_name, ".." ) != 0 )
      {
         closedir( directory );
         abort( );
      }
   }
   closedir( directory );
}

static void write_fixture_file( const char *directory )
{
   size_t length = strlen( directory );
   char *subdirectory = malloc( length + sizeof "/sub" );
   char *path = malloc( length + sizeof "/sub/data.bin" );
   int descriptor;

   if( subdirectory == NULL || path == NULL )
      abort( );
   snprintf( subdirectory, length + sizeof "/sub", "%s/sub", directory );
   if( mkdir( subdirectory, 0700 ) != 0 )
      abort( );
   snprintf( path, length + sizeof "/sub/data.bin", "%s/data.bin", subdirectory );
   free( subdirectory );
   descriptor = open( path, O_WRONLY | O_CREAT | O_EXCL, 0600 );
   free( path );
   if( descriptor < 0 )
      abort( );
   if( write( descriptor, "data", 4 ) != 4 )
   {
      close( descriptor );
      abort( );
   }
   if( close( descriptor ) != 0 )
      abort( );
}

void retro_init( void )
{
   if( !load_frontend_ready( ) )
      abort( );
   load_exercise_callbacks( );
   append_marker( "init\n" );
}

void retro_get_system_info( struct retro_system_info *info )
{
   if( info == NULL )
      abort( );
   info->library_name = "load-env";
   info->library_version = "1";
   info->valid_extensions = "bin";
   info->need_fullpath = false;
   info->block_extract = false;
}

bool retro_load_game( const struct retro_game_info *info )
{
   const char *system_dir = NULL;
   const char *save_dir = NULL;
   const char *assets_dir = NULL;
   enum retro_pixel_format format;

   if( !load_frontend_ready( ) )
      abort( );
   if( info == NULL || info->path == NULL || info->data == NULL || info->size == 0 )
      abort( );
   if( load_environment( RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, NULL ) )
      abort( );
   format = RETRO_PIXEL_FORMAT_0RGB1555;
   if( load_environment( RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, &format ) )
      abort( );
   format = (enum retro_pixel_format)3;
   if( load_environment( RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, &format ) )
      abort( );
   format = RETRO_PIXEL_FORMAT_RGB565;
   if( !load_environment( RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, &format ) )
      abort( );
   format = RETRO_PIXEL_FORMAT_XRGB8888;
   if( !load_environment( RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, &format ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS, NULL ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_SET_CONTROLLER_INFO, NULL ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_SET_MEMORY_MAPS, NULL ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_SET_MEMORY_MAPS | RETRO_ENVIRONMENT_EXPERIMENTAL, NULL ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_SET_SUPPORT_ACHIEVEMENTS, NULL ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_SET_SUPPORT_ACHIEVEMENTS | RETRO_ENVIRONMENT_EXPERIMENTAL, NULL ) )
      abort( );
   if( load_environment( RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY, NULL ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY, &system_dir ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY, &save_dir ) )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_GET_CORE_ASSETS_DIRECTORY, &assets_dir ) )
      abort( );
   if( system_dir == NULL || save_dir == NULL || assets_dir == NULL )
      abort( );
   if( strcmp( system_dir, save_dir ) != 0 || strcmp( system_dir, assets_dir ) != 0 )
      abort( );
   expect_empty_directory( system_dir );
   append_marker( "dir=" );
   append_marker( system_dir );
   append_marker( "\n" );
   write_fixture_file( system_dir );
   append_marker( "load\n" );
   return true;
}

void retro_unload_game( void )
{
   append_marker( "unload\n" );
}

void retro_deinit( void )
{
   append_marker( "deinit\n" );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_LOAD_FAILURE
static void write_failure_file( const char *directory )
{
   size_t length = strlen( directory );
   char *path = malloc( length + sizeof "/leftover.dat" );
   int descriptor;

   if( path == NULL )
      abort( );
   snprintf( path, length + sizeof "/leftover.dat", "%s/leftover.dat", directory );
   descriptor = open( path, O_WRONLY | O_CREAT | O_EXCL, 0600 );
   free( path );
   if( descriptor < 0 )
      abort( );
   if( write( descriptor, "x", 1 ) != 1 )
   {
      close( descriptor );
      abort( );
   }
   if( close( descriptor ) != 0 )
      abort( );
}

void retro_init( void )
{
   if( !load_frontend_ready( ) )
      abort( );
   load_exercise_callbacks( );
   append_marker( "init\n" );
}

void retro_get_system_info( struct retro_system_info *info )
{
   if( info == NULL )
      abort( );
   info->library_name = "load-failure";
   info->library_version = "1";
   info->valid_extensions = "bin";
   info->need_fullpath = false;
   info->block_extract = false;
}

bool retro_load_game( const struct retro_game_info *info )
{
   const char *system_dir = NULL;

   if( !load_frontend_ready( ) )
      abort( );
   if( info == NULL || info->path == NULL || info->data == NULL || info->size == 0 )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY, &system_dir ) ||
       system_dir == NULL )
      abort( );
   append_marker( "dir=" );
   append_marker( system_dir );
   append_marker( "\n" );
   write_failure_file( system_dir );
   append_marker( "load\n" );
   return false;
}

void retro_unload_game( void )
{
   append_marker( "unload\n" );
}

void retro_deinit( void )
{
   append_marker( "deinit\n" );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_HANG_LOAD
void retro_init( void )
{
   if( !load_frontend_ready( ) )
      abort( );
   load_exercise_callbacks( );
   append_marker( "init\n" );
}

void retro_get_system_info( struct retro_system_info *info )
{
   if( info == NULL )
      abort( );
   info->library_name = "hang-load";
   info->library_version = "1";
   info->valid_extensions = "bin";
   info->need_fullpath = false;
   info->block_extract = false;
}

bool retro_load_game( const struct retro_game_info *info )
{
   const char *system_dir = NULL;

   if( !load_frontend_ready( ) )
      abort( );
   if( info == NULL || info->path == NULL )
      abort( );
   if( !load_environment( RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY, &system_dir ) ||
       system_dir == NULL )
      abort( );
   append_marker( "dir=" );
   append_marker( system_dir );
   append_marker( "\n" );
   for( ;; )
      pause( );
}

void retro_unload_game( void )
{
   append_marker( "unload\n" );
}

void retro_deinit( void )
{
   append_marker( "deinit\n" );
}
#endif

#if PROBE_FIXTURE_KIND == FIXTURE_LOAD_MISSING
void retro_init( void )
{
   if( !load_frontend_ready( ) )
      abort( );
   load_exercise_callbacks( );
   append_marker( "init\n" );
}

void retro_get_system_info( struct retro_system_info *info )
{
   if( info == NULL )
      abort( );
   info->library_name = "load-missing";
   info->library_version = "1";
   info->valid_extensions = "bin";
   info->need_fullpath = false;
   info->block_extract = false;
}

void retro_unload_game( void )
{
   append_marker( "unload\n" );
}

void retro_deinit( void )
{
   append_marker( "deinit\n" );
}
#endif
