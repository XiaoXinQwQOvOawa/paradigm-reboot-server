/* Paradigm Reboot 用户前端 Rating 变化折线图（无第三方依赖，纯 SVG） */
(function () {
    'use strict';

    var SVG_NS = 'http://www.w3.org/2000/svg';
    var host = document.getElementById('ptt-chart');
    var dataEl = document.getElementById('ptt-history-data');
    var tabs = document.getElementById('ptt-range-tabs');
    var sub = document.getElementById('ptt-chart-sub');

    if (!host || !dataEl) {
        return;
    }

    /* 数据格式：[[毫秒时间戳, Rating], ...]，按时间升序 */
    var points = [];
    try {
        points = JSON.parse(dataEl.textContent || '[]');
    } catch (err) {
        points = [];
    }
    if (!Array.isArray(points)) {
        points = [];
    }
    points = points.filter(function (p) {
        return Array.isArray(p) && p.length >= 2 && isFinite(p[0]) && isFinite(p[1]);
    });

    var PAD = { top: 18, right: 18, bottom: 28, left: 52 };
    var MAX_DRAW_POINTS = 900;
    var range = 'all';
    var current = null;

    function el(name, attrs) {
        var node = document.createElementNS(SVG_NS, name);
        if (attrs) {
            Object.keys(attrs).forEach(function (key) {
                node.setAttribute(key, attrs[key]);
            });
        }
        return node;
    }

    function fmt(value) {
        return (Math.round(value * 1000) / 1000).toFixed(3);
    }

    function pad2(n) {
        return n < 10 ? '0' + n : '' + n;
    }

    function fmtDate(ts, withYear) {
        var d = new Date(ts);
        var md = pad2(d.getMonth() + 1) + '-' + pad2(d.getDate());
        return withYear ? d.getFullYear() + '-' + md : md;
    }

    function fmtDateTime(ts) {
        var d = new Date(ts);
        return d.getFullYear() + '-' + pad2(d.getMonth() + 1) + '-' + pad2(d.getDate())
            + ' ' + pad2(d.getHours()) + ':' + pad2(d.getMinutes());
    }

    /* 按所选区间取数据：draw 含区间前的一个点用于连线起点，stats 只统计区间内的点 */
    function series() {
        if (points.length === 0) {
            return { draw: [], stats: [] };
        }
        if (range === 'all') {
            return { draw: points.slice(), stats: points.slice() };
        }
        var days = parseInt(range, 10);
        if (!days || days <= 0) {
            return { draw: points.slice(), stats: points.slice() };
        }
        var cutoff = Date.now() - days * 86400000;
        var start = -1;
        for (var i = 0; i < points.length; i++) {
            if (points[i][0] >= cutoff) {
                start = i;
                break;
            }
        }
        if (start < 0) {
            return { draw: [], stats: [] };
        }
        var inside = points.slice(start);
        return {
            draw: start > 0 ? [points[start - 1]].concat(inside) : inside,
            stats: inside
        };
    }

    function decimate(list, max) {
        if (list.length <= max) {
            return list;
        }
        var out = [];
        var step = (list.length - 1) / (max - 1);
        for (var i = 0; i < max; i++) {
            out.push(list[Math.round(i * step)]);
        }
        return out;
    }

    /* 计算好看的 Y 轴刻度 */
    function niceScale(min, max, tickCount) {
        if (!isFinite(min) || !isFinite(max)) {
            min = 0;
            max = 1;
        }
        if (max - min < 0.0001) {
            min -= 0.5;
            max += 0.5;
        }
        var raw = (max - min) / tickCount;
        var mag = Math.pow(10, Math.floor(Math.log(raw) / Math.LN10));
        var norm = raw / mag;
        var mult = 1;
        if (norm > 5) {
            mult = 10;
        } else if (norm > 2) {
            mult = 5;
        } else if (norm > 1) {
            mult = 2;
        }
        var step = mult * mag;
        var lo = Math.floor(min / step) * step;
        var hi = Math.ceil(max / step) * step;
        var values = [];
        for (var v = lo; v <= hi + step / 2; v += step) {
            values.push(Math.round(v * 1000) / 1000);
        }
        return { min: lo, max: hi, values: values };
    }

    function showEmpty(message) {
        var box = document.createElement('div');
        box.className = 'chart-empty';
        box.textContent = message;
        host.appendChild(box);
    }

    function setSub(text) {
        if (sub) {
            sub.textContent = text;
        }
    }

    function render() {
        host.innerHTML = '';
        current = null;

        if (points.length === 0) {
            if (tabs) {
                tabs.hidden = true;
            }
            setSub('上传成绩时自动记录');
            showEmpty('还没有 PTT 记录，上传一次成绩后就会自动出现。');
            return;
        }

        if (tabs) {
            tabs.hidden = false;
        }

        var data = series();
        if (data.stats.length === 0) {
            setSub('该时间段内没有记录');
            showEmpty('该时间段内还没有 PTT 记录，换个时间范围试试。');
            return;
        }

        var statsValues = data.stats.map(function (p) { return p[1]; });
        var statMax = Math.max.apply(null, statsValues);
        var statMin = Math.min.apply(null, statsValues);
        setSub('最近 ' + fmt(data.stats[data.stats.length - 1][1])
            + ' · 最高 ' + fmt(statMax)
            + ' · 最低 ' + fmt(statMin)
            + ' · 共 ' + data.stats.length + ' 条记录');

        var width = Math.max(320, Math.round(host.clientWidth || host.getBoundingClientRect().width || 640));
        var height = width < 520 ? 210 : 260;
        var plotW = width - PAD.left - PAD.right;
        var plotH = height - PAD.top - PAD.bottom;

        var drawPoints = decimate(data.draw, MAX_DRAW_POINTS);
        var tsMin = drawPoints[0][0];
        var tsMax = drawPoints[drawPoints.length - 1][0];
        if (tsMax === tsMin) {
            tsMin -= 3600000;
            tsMax += 3600000;
        }

        var scale = niceScale(
            Math.min.apply(null, statsValues),
            Math.max.apply(null, statsValues),
            4
        );

        function xOf(ts) {
            return PAD.left + (ts - tsMin) / (tsMax - tsMin) * plotW;
        }

        function yOf(v) {
            return PAD.top + (1 - (v - scale.min) / (scale.max - scale.min)) * plotH;
        }

        var svg = el('svg', {
            width: width,
            height: height,
            viewBox: '0 0 ' + width + ' ' + height,
            role: 'img',
            'aria-label': 'PTT 变化折线图'
        });

        var defs = el('defs');
        var grad = el('linearGradient', { id: 'ptt-area-grad', x1: '0', y1: '0', x2: '0', y2: '1' });
        grad.appendChild(el('stop', { offset: '0%', 'stop-color': '#cdb9ff', 'stop-opacity': '0.34' }));
        grad.appendChild(el('stop', { offset: '100%', 'stop-color': '#cdb9ff', 'stop-opacity': '0' }));
        defs.appendChild(grad);
        svg.appendChild(defs);

        scale.values.forEach(function (v) {
            var gy = yOf(v);
            svg.appendChild(el('line', {
                x1: PAD.left, y1: gy, x2: width - PAD.right, y2: gy, 'class': 'chart-grid'
            }));
            var label = el('text', {
                x: PAD.left - 10, y: gy + 4, 'text-anchor': 'end', 'class': 'chart-axis'
            });
            label.textContent = fmt(v);
            svg.appendChild(label);
        });

        var spanDays = (tsMax - tsMin) / 86400000;
        var labelCount = width < 520 ? 2 : 3;
        if (drawPoints.length === 1) {
            // 只有一个点时 x 轴没有跨度，只标一个日期
            labelCount = 1;
        }
        for (var i = 0; i < labelCount; i++) {
            var ratio = labelCount === 1 ? 0.5 : i / (labelCount - 1);
            var ts = tsMin + (tsMax - tsMin) * ratio;
            var anchor = 'middle';
            if (labelCount > 1 && i === 0) {
                anchor = 'start';
            } else if (labelCount > 1 && i === labelCount - 1) {
                anchor = 'end';
            }
            var xLabel = el('text', {
                x: xOf(ts), y: height - 8, 'text-anchor': anchor, 'class': 'chart-axis'
            });
            xLabel.textContent = fmtDate(ts, spanDays > 180);
            svg.appendChild(xLabel);
        }

        if (drawPoints.length > 1) {
            var line = '';
            drawPoints.forEach(function (p, index) {
                line += (index === 0 ? 'M' : 'L') + xOf(p[0]).toFixed(2) + ' ' + yOf(p[1]).toFixed(2);
            });
            var bottom = PAD.top + plotH;
            var area = line
                + 'L' + xOf(drawPoints[drawPoints.length - 1][0]).toFixed(2) + ' ' + bottom
                + 'L' + xOf(drawPoints[0][0]).toFixed(2) + ' ' + bottom + 'Z';
            svg.appendChild(el('path', { d: area, fill: 'url(#ptt-area-grad)', stroke: 'none' }));
            svg.appendChild(el('path', { d: line, fill: 'none', 'class': 'chart-line' }));
        }

        var lastPoint = drawPoints[drawPoints.length - 1];
        svg.appendChild(el('circle', {
            cx: xOf(lastPoint[0]).toFixed(2),
            cy: yOf(lastPoint[1]).toFixed(2),
            r: 4.5,
            'class': 'chart-dot'
        }));

        var crosshair = el('line', {
            x1: 0, y1: PAD.top, x2: 0, y2: PAD.top + plotH,
            'class': 'chart-crosshair', visibility: 'hidden'
        });
        var hoverDot = el('circle', { r: 4.5, 'class': 'chart-hover-dot', visibility: 'hidden' });
        svg.appendChild(crosshair);
        svg.appendChild(hoverDot);
        host.appendChild(svg);

        var tooltip = document.createElement('div');
        tooltip.className = 'chart-tooltip';
        tooltip.hidden = true;
        host.appendChild(tooltip);

        current = {
            width: width,
            height: height,
            drawPoints: drawPoints,
            xOf: xOf,
            yOf: yOf,
            crosshair: crosshair,
            hoverDot: hoverDot,
            tooltip: tooltip
        };
    }

    function pointerX(event) {
        if (event.touches && event.touches.length) {
            return event.touches[0].clientX;
        }
        return event.clientX;
    }

    function showNearest(clientX) {
        if (current === null) {
            return;
        }
        var box = host.getBoundingClientRect();
        var px = clientX - box.left;
        if (px < PAD.left || px > current.width - PAD.right) {
            hideNearest();
            return;
        }

        var nearest = current.drawPoints[0];
        var best = Infinity;
        current.drawPoints.forEach(function (p) {
            var dist = Math.abs(current.xOf(p[0]) - px);
            if (dist < best) {
                best = dist;
                nearest = p;
            }
        });

        var cx = current.xOf(nearest[0]);
        var cy = current.yOf(nearest[1]);
        current.crosshair.setAttribute('x1', cx.toFixed(2));
        current.crosshair.setAttribute('x2', cx.toFixed(2));
        current.crosshair.setAttribute('visibility', 'visible');
        current.hoverDot.setAttribute('cx', cx.toFixed(2));
        current.hoverDot.setAttribute('cy', cy.toFixed(2));
        current.hoverDot.setAttribute('visibility', 'visible');

        current.tooltip.textContent = fmt(nearest[1]) + ' · ' + fmtDateTime(nearest[0]);
        current.tooltip.hidden = false;
        var tw = current.tooltip.offsetWidth;
        var left = cx + 12;
        if (left + tw > current.width - 4) {
            left = cx - tw - 12;
        }
        current.tooltip.style.left = Math.max(4, left) + 'px';
        current.tooltip.style.top = Math.max(4, cy - 36) + 'px';
    }

    function hideNearest() {
        if (current === null) {
            return;
        }
        current.crosshair.setAttribute('visibility', 'hidden');
        current.hoverDot.setAttribute('visibility', 'hidden');
        current.tooltip.hidden = true;
    }

    host.addEventListener('mousemove', function (event) {
        showNearest(pointerX(event));
    });
    host.addEventListener('mouseleave', hideNearest);
    host.addEventListener('touchstart', function (event) {
        showNearest(pointerX(event));
    }, { passive: true });
    host.addEventListener('touchmove', function (event) {
        showNearest(pointerX(event));
    }, { passive: true });
    host.addEventListener('touchend', hideNearest);

    if (tabs) {
        tabs.addEventListener('click', function (event) {
            var target = event.target;
            while (target && target !== tabs && !target.getAttribute('data-ptt-range')) {
                target = target.parentNode;
            }
            if (!target || target === tabs) {
                return;
            }
            var next = target.getAttribute('data-ptt-range');
            if (!next || next === range) {
                return;
            }
            range = next;
            Array.prototype.forEach.call(tabs.querySelectorAll('button'), function (btn) {
                btn.classList.toggle('active', btn === target);
            });
            render();
        });
    }

    var resizeTimer = null;
    window.addEventListener('resize', function () {
        clearTimeout(resizeTimer);
        resizeTimer = setTimeout(render, 150);
    });

    render();
})();
