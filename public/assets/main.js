/* Paradigm Reboot Server · user center front-end script */
(function () {
    'use strict';

    var csrfMeta = document.querySelector('meta[name="csrf-token"]');
    var csrfToken = csrfMeta ? csrfMeta.getAttribute('content') : '';

    /* ---------- 注册页：发送验证码 ---------- */
    var sendBtn = document.getElementById('send-code-btn');
    var codeInput = document.getElementById('code');
    var emailInput = document.getElementById('email');

    function cooldown(seconds) {
        if (!sendBtn) return;
        var label = sendBtn.querySelector('span') || sendBtn;
        sendBtn.disabled = true;
        var remain = seconds;
        label.textContent = remain + 's';
        var timer = setInterval(function () {
            remain -= 1;
            if (remain <= 0) {
                clearInterval(timer);
                sendBtn.disabled = false;
                label.textContent = '发送验证码';
            } else {
                label.textContent = remain + 's';
            }
        }, 1000);
    }

    if (sendBtn && emailInput) {
        sendBtn.addEventListener('click', function () {
            var email = emailInput.value.trim();

            if (!email || email.indexOf('@') < 0 || email.indexOf('.') < 0) {
                showAlert('请先输入正确的邮箱地址', 'error');
                return;
            }

            var endpoint = sendBtn.getAttribute('data-endpoint') || 'api/send_code.php';
            var label = sendBtn.querySelector('span') || sendBtn;

            sendBtn.disabled = true;
            label.textContent = '发送中…';

            fetch(endpoint, {
                method: 'POST',
                headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8' },
                body: 'email=' + encodeURIComponent(email) + '&_csrf=' + encodeURIComponent(csrfToken)
            })
                .then(function (res) { return res.json(); })
                .then(function (data) {
                    if (data && data.ok) {
                        showAlert(data.message || '验证码已发送', 'success');
                        if (codeInput) codeInput.focus();
                        cooldown(60);
                    } else {
                        showAlert((data && data.message) || '发送失败，请重试', 'error');
                        sendBtn.disabled = false;
                        label.textContent = '发送验证码';
                    }
                })
                .catch(function () {
                    showAlert('网络错误，请重试', 'error');
                    sendBtn.disabled = false;
                    label.textContent = '发送验证码';
                });
        });
    }

    /* ---------- 提示条 ---------- */
    var alertBox = null;

    function showAlert(message, type) {
        if (!alertBox) {
            alertBox = document.createElement('div');
            alertBox.className = 'alert';

            var card = document.querySelector('.auth-card');
            var form = card ? card.querySelector('form') : null;

            if (card) {
                if (form) {
                    card.insertBefore(alertBox, form);
                } else {
                    card.appendChild(alertBox);
                }
            } else {
                var stack = document.querySelector('.page-stack');
                if (stack) {
                    stack.insertBefore(alertBox, stack.firstChild);
                }
            }
        }
        alertBox.className = 'alert alert-' + (type === 'success' ? 'success' : 'error');
        alertBox.textContent = message;
    }

    /* ---------- 复制按钮 ---------- */
    var copyBtns = document.querySelectorAll('.copy-btn');
    copyBtns.forEach(function (btn) {
        btn.addEventListener('click', function () {
            var text = btn.getAttribute('data-copy') || '';
            var label = btn.querySelector('span');
            var original = label ? label.textContent : btn.textContent;

            var done = function () {
                if (label) {
                    label.textContent = '已复制';
                } else {
                    btn.classList.add('is-copied');
                    btn.setAttribute('title', '已复制');
                }
                setTimeout(function () {
                    if (label) {
                        label.textContent = original;
                    } else {
                        btn.classList.remove('is-copied');
                        btn.setAttribute('title', '复制邀请码');
                    }
                }, 1400);
            };

            if (navigator.clipboard && navigator.clipboard.writeText) {
                navigator.clipboard.writeText(text).then(done).catch(function () {
                    fallbackCopy(text, btn, done);
                });
            } else {
                fallbackCopy(text, btn, done);
            }
        });
    });

    function fallbackCopy(text, btn, done) {
        var ta = document.createElement('textarea');
        ta.value = text;
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.select();
        try {
            document.execCommand('copy');
            done();
        } catch (err) {
            if (btn) btn.setAttribute('title', '复制失败');
        }
        document.body.removeChild(ta);
    }

    /* ---------- 移动端侧栏 ---------- */
    var navToggle = document.getElementById('nav-toggle');
    var scrim = document.getElementById('sidebar-scrim');
    var body = document.body;

    function closeSidebar() {
        body.classList.remove('sidebar-open');
        if (navToggle) navToggle.setAttribute('aria-expanded', 'false');
        if (scrim) scrim.hidden = true;
    }

    function openSidebar() {
        body.classList.add('sidebar-open');
        if (navToggle) navToggle.setAttribute('aria-expanded', 'true');
        if (scrim) scrim.hidden = false;
    }

    if (navToggle) {
        navToggle.addEventListener('click', function () {
            if (body.classList.contains('sidebar-open')) {
                closeSidebar();
            } else {
                openSidebar();
            }
        });
    }

    if (scrim) {
        scrim.addEventListener('click', closeSidebar);
    }

    document.addEventListener('keydown', function (event) {
        if (event.key === 'Escape') {
            closeSidebar();
        }
    });

    document.querySelectorAll('.sidebar .nav-link').forEach(function (link) {
        link.addEventListener('click', function () {
            if (window.matchMedia('(max-width: 1024px)').matches) {
                closeSidebar();
            }
        });
    });

    window.addEventListener('resize', function () {
        if (window.innerWidth > 1024) {
            closeSidebar();
        }
    });

    /* ---------- 通知面板 ---------- */
    var notifyRoot = document.getElementById('notify');
    var notifyToggle = document.getElementById('notify-toggle');
    var notifyPanel = document.getElementById('notify-panel');

    if (notifyRoot && notifyToggle && notifyPanel) {
        var setNotifyOpen = function (open) {
            notifyPanel.hidden = !open;
            notifyToggle.setAttribute('aria-expanded', open ? 'true' : 'false');
        };

        notifyToggle.addEventListener('click', function () {
            setNotifyOpen(notifyPanel.hidden);
        });

        document.addEventListener('click', function (event) {
            if (!notifyRoot.contains(event.target)) {
                setNotifyOpen(false);
            }
        });

        document.addEventListener('keydown', function (event) {
            if (event.key === 'Escape') {
                setNotifyOpen(false);
            }
        });

        var readAllBtn = document.getElementById('notify-read-all');
        if (readAllBtn) {
            readAllBtn.addEventListener('click', function () {
                var endpoint = readAllBtn.getAttribute('data-endpoint') || 'api/notifications_read.php';                var csrf = readAllBtn.getAttribute('data-csrf') || '';
                var original = readAllBtn.textContent;

                readAllBtn.disabled = true;
                readAllBtn.textContent = '处理中…';

                fetch(endpoint, {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8' },
                    body: 'csrf=' + encodeURIComponent(csrf)
                })
                    .then(function (res) { return res.json(); })
                    .then(function (data) {
                        if (data && data.ok) {
                            var badge = notifyRoot.querySelector('.notify-badge');
                            if (badge) badge.remove();
                            notifyRoot.querySelectorAll('.notify-item.is-unread').forEach(function (item) {
                                item.classList.remove('is-unread');
                            });
                            readAllBtn.remove();
                            showAlert('通知已全部标记为已读', 'success');
                        } else {
                            readAllBtn.disabled = false;
                            readAllBtn.textContent = original;
                            showAlert((data && data.message) || '操作失败，请重试', 'error');
                        }
                    })
                    .catch(function () {
                        readAllBtn.disabled = false;
                        readAllBtn.textContent = original;
                        showAlert('网络错误，请重试', 'error');
                    });
            });
        }
    }

    /* ---------- 实时时钟 ---------- */
    var clock = document.getElementById('night-clock');

    function tick() {
        if (!clock) return;
        var now = new Date();
        var hh = String(now.getHours()).padStart(2, '0');
        var mm = String(now.getMinutes()).padStart(2, '0');
        clock.textContent = hh + ':' + mm;
    }

    if (clock) {
        tick();
        setInterval(tick, 30000);
    }
})();
