/*
 * Exit-Land pro App: fragt kaskade vor jeder TCP-Verbindung, welches Ziel Tor bekommen soll.
 *
 * hev-socks5-tunnel sieht von einer Verbindung nur Adressen und Ports. Welcher App sie gehört, verrät
 * Android der VPN-App zu genau diesem Paar (ConnectivityManager.getConnectionOwnerUid). Deshalb geht es
 * samt dem Ziel an AppExits.kt, und die Antwort lautet: Ziel behalten, anderes Ziel oder ablehnen.
 *
 * Das Submodul bleibt unverändert: Der Linker lenkt hev_socks5_client_set_auth() mit --wrap hierher.
 * hev ruft es je Verbindung nach dem Verbinden mit Tor auf, und nur, wenn in tunnel.yml ein Benutzername
 * steht. Der ist hier der Port von AppExits, das Kennwort das Geheimnis dafür (siehe TorConfig.tunnel).
 * Ohne Regeln für Apps fehlt beides, dann läuft nichts von dieser Datei.
 *
 * Frage:   Geheimnis (32) · 4 oder 6 · Quelle · Port · Ziel · Port · Länge · Name (leer bei einer Adresse)
 * Antwort: Status · Länge · Name
 * Adressen und Ports in Netzwerk-Reihenfolge, eine Verbindung je Frage.
 */

#include <arpa/inet.h>
#include <netinet/in.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>

#include <lwip/tcp.h>

/* Reihenfolge wie in hev, die Dateien bauen aufeinander auf. */
#include <hev-task.h>
#include <hev-task-io.h>
#include <hev-task-io-socket.h>
#include <hev-task-mutex.h>
#include <hev-memory-allocator.h>
#include <hev-socks5-misc.h>

#include "hev-socks5-session-tcp.h"

/* Länger als AppExits wartet: Kurz nach dem Verbinden fehlt dort noch Tors Relay-Liste. */
#define ANSWER_TIMEOUT 40000
#define SECRET_LEN 32

enum
{
    KEEP = 0,
    RENAME = 1,
    /* Alles andere: ablehnen. */
};

typedef struct
{
    uint8_t status;
    char name[256];
} Answer;

static uint8_t *
put (uint8_t *p, const void *data, size_t len)
{
    memcpy (p, data, len);
    return p + len;
}

static uint8_t *
put_end (uint8_t *p, const ip_addr_t *ip, uint16_t port)
{
    port = htons (port);
    p = put (p, ip, IP_IS_V4 (ip) ? 4 : 16);
    return put (p, &port, sizeof (port));
}

static int
ask (HevSocks5 *self, int port, const uint8_t *question, size_t len, Answer *a)
{
    struct sockaddr_in addr = { 0 };
    HevTask *task = hev_task_self ();
    uint8_t head[2];
    int res = -1;
    int fd;

    addr.sin_family = AF_INET;
    addr.sin_port = htons (port);
    addr.sin_addr.s_addr = htonl (INADDR_LOOPBACK);

    fd = hev_task_io_socket_socket (AF_INET, SOCK_STREAM, 0);
    if (fd < 0)
        return -1;
    if (hev_task_add_fd (task, fd, POLLIN | POLLOUT) < 0)
        hev_task_mod_fd (task, fd, POLLIN | POLLOUT);

    if (hev_task_io_socket_connect (fd, (struct sockaddr *)&addr, sizeof (addr),
                                    hev_socks5_task_io_yielder, self) < 0)
        goto out;
    if (hev_task_io_socket_send (fd, question, len, MSG_WAITALL | MSG_NOSIGNAL,
                                 hev_socks5_task_io_yielder, self) != (ssize_t)len)
        goto out;
    if (hev_task_io_socket_recv (fd, head, 2, MSG_WAITALL,
                                 hev_socks5_task_io_yielder, self) != 2)
        goto out;
    if (head[1] && hev_task_io_socket_recv (fd, a->name, head[1], MSG_WAITALL,
                                            hev_socks5_task_io_yielder, self) != head[1])
        goto out;
    a->status = head[0];
    a->name[head[1]] = '\0';
    res = 0;

out:
    hev_task_del_fd (task, fd);
    hev_task_io_close (fd);
    return res;
}

static void
route (HevSocks5SessionTCP *self, int port, const char *secret)
{
    /* Nach dem ersten Warten kann die Verbindung der App weg sein (pcb = NULL): vorher kopieren. */
    const struct tcp_pcb *pcb = self->pcb;
    HevSocks5Addr *to = self->base.addr;
    uint8_t question[SECRET_LEN + 1 + 2 * (16 + 2) + 1 + 255];
    uint8_t *p = question;
    uint16_t to_port = 0;
    Answer a;
    int res = -1;

    if (pcb && to && strlen (secret) == SECRET_LEN) {
        uint8_t len = to->atype == HEV_SOCKS5_ADDR_TYPE_NAME ? to->domain.len : 0;

        to_port = htons (pcb->local_port);
        p = put (p, secret, SECRET_LEN);
        *p++ = IP_IS_V4 (&pcb->remote_ip) ? 4 : 6;
        /* Aus Sicht von lwIP ist die App die Gegenseite. */
        p = put_end (p, &pcb->remote_ip, pcb->remote_port);
        p = put_end (p, &pcb->local_ip, pcb->local_port);
        *p++ = len;
        p = put (p, to->domain.addr, len);

        hev_socks5_set_timeout (HEV_SOCKS5 (self), ANSWER_TIMEOUT);
        res = ask (HEV_SOCKS5 (self), port, question, p - question, &a);
        if (res == 0 && a.status == KEEP)
            return;
    }

    /* Ohne Ziel bricht hev ab: lieber keine Verbindung als eine über das falsche Land. */
    self->base.addr = NULL;
    if (to)
        hev_free (to);
    if (res == 0 && a.status == RENAME && a.name[0]) {
        to = hev_malloc (sizeof (HevSocks5Addr));
        if (to)
            hev_socks5_addr_from_name (to, a.name, to_port);
        self->base.addr = to;
    }
}

void __wrap_hev_socks5_client_set_auth (HevSocks5Client *self, const char *user,
                                        const char *pass);

void
__wrap_hev_socks5_client_set_auth (HevSocks5Client *self, const char *user,
                                   const char *pass)
{
    /* UDP kennt Tor nicht und lehnt es ab, da gibt es nichts zu fragen. */
    if (HEV_SOCKS5 (self)->type == HEV_SOCKS5_TYPE_TCP)
        route (HEV_SOCKS5_SESSION_TCP (self), atoi (user), pass);
}
