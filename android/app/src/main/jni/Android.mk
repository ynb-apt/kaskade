# Baut hev-socks5-tunnel (Git-Submodul, unverändert) zusammen mit app-exits.c als libkaskade-tunnel.so.
KASKADE_JNI := $(call my-dir)

# Definiert die Bibliotheken von hev und dessen Quellen und Schalter (HEV_SOCKS5_TUNNEL_*).
include $(KASKADE_JNI)/hev-socks5-tunnel/Android.mk

LOCAL_PATH := $(KASKADE_JNI)/hev-socks5-tunnel
include $(CLEAR_VARS)
LOCAL_MODULE := kaskade-tunnel
LOCAL_SRC_FILES := $(HEV_SOCKS5_TUNNEL_SRC) ../app-exits.c
LOCAL_C_INCLUDES := $(HEV_SOCKS5_TUNNEL_INCLUDES)
# Wie bei hev-socks5-tunnel im Submodul.
LOCAL_CFLAGS := -DFD_SET_DEFINED -DSOCKLEN_T_DEFINED -DENABLE_LIBRARY
LOCAL_CFLAGS += -fno-stack-clash-protection $(VERSION_CFLAGS)
ifeq ($(TARGET_ARCH_ABI),armeabi-v7a)
LOCAL_CFLAGS += -mfpu=neon
endif
LOCAL_STATIC_LIBRARIES := yaml lwip hev-task-system
LOCAL_LDFLAGS := $(HEV_SOCKS5_TUNNEL_LDFLAGS) -Wl,--wrap=hev_socks5_client_set_auth
include $(BUILD_SHARED_LIBRARY)
