# Source this before Android builds:  source scripts/env.sh
export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/29.0.14206865"
export ANDROID_NDK_HOME="$ANDROID_NDK_ROOT"
export PATH="$PATH:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools"

# No system JDK on this host (sudo unavailable); sdkmanager needs Java 17+.
export JAVA_HOME="$HOME/.local/jdk/jdk-17.0.20+8-jre"
export PATH="$PATH:$JAVA_HOME/bin"
