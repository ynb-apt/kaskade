package io.github.ynb_apt.kaskade

/**
 * JNI-Brücke zu hev-socks5-tunnel (Git-Submodul unter src/main/jni, gebaut zusammen mit app-exits.c).
 * Namen und Signaturen gibt hev-jni.c vor; es registriert die Funktionen beim Laden an dieser Klasse.
 */
@Suppress("FunctionName")
object Tunnel {
    init {
        System.loadLibrary("kaskade-tunnel")
    }

    /** Startet den Tunnel in einem eigenen Thread; [fd] ist die VPN-Schnittstelle. */
    @JvmStatic external fun TProxyStartService(configPath: String, fd: Int): Boolean

    /** Hält den Tunnel an und wartet, bis sein Thread beendet ist. */
    @JvmStatic external fun TProxyStopService(): Boolean

    @JvmStatic external fun TProxyIsRunning(): Boolean

    /** Gesendete Pakete, gesendete Bytes, empfangene Pakete, empfangene Bytes. */
    @JvmStatic external fun TProxyGetStats(): LongArray
}
