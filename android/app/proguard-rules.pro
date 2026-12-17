# hev-jni.c sucht die Klasse und ihre native-Methoden per Name.
-keep class io.github.ynb_apt.kaskade.Tunnel { *; }
# libtor greift per JNI auf Felder von TorService zu; jtorctl wird per Name benutzt.
-keep class org.torproject.jni.** { *; }
-keep class net.freehaven.tor.control.** { *; }
# IPtProxy (gomobile): der Go-Teil ruft Klassen und Methoden per JNI beim Namen auf.
-keep class go.** { *; }
-keep class IPtProxy.** { *; }
