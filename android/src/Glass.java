package app.restvpn;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.text.TextUtils;
import android.view.*;
import android.widget.*;

import java.util.Locale;

/** Small, resolution-independent UI kit shared by the dashboard and sheets. */
final class Glass {
    static final int LIGHT = 0xfff5f8fc,
            MUTED = 0xffa4b1c4,
            ICE = 0xffc7d9ee,
            MINT = 0xff54eac6,
            BLUE = 0xff8fc6ff,
            WARN = 0xffffc38e,
            RED = 0xffffa69e;
    static final int CARD = 0, SELECTED = 1, INSET = 2, BUTTON = 3, NAV = 4, HERO = 5, SHEET = 6;
    static final int HOME = 1,
            SERVERS = 2,
            SETTINGS = 3,
            POWER = 4,
            COPY = 5,
            SIGNAL = 6,
            DOWN = 7,
            UP = 8,
            GLOBE = 9,
            ROUTE = 10,
            APPS = 11,
            ARROW = 12,
            ADD = 13,
            SEARCH = 14,
            CHECK = 15,
            REFRESH = 16,
            TRASH = 17,
            BOLT = 18,
            CLIP = 19,
            LINK = 20,
            CLOSE = 21,
            SHIELD = 22,
            LOG = 23,
            INFO = 24,
            PHONE = 25;
    final Context ctx;
    final float density;
    final boolean compact, shortScreen;
    private final Typeface regular, semibold, bold, heavy;

    Glass(Context c) {
        ctx = c;
        density = c.getResources().getDisplayMetrics().density;
        compact = c.getResources().getConfiguration().screenWidthDp < 370;
        shortScreen = c.getResources().getDisplayMetrics().heightPixels / density < 785;
        regular = font(530);
        semibold = font(650);
        bold = font(740);
        heavy = font(800);
    }

    private Typeface font(int w) {
        return new Typeface.Builder(ctx.getAssets(), "manrope.ttf")
                .setFontVariationSettings("'wght' " + w)
                .build();
    }

    int dp(float v) {
        return Math.round(v * density);
    }

    LinearLayout box(boolean row) {
        LinearLayout l = new LinearLayout(ctx);
        l.setOrientation(row ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        l.setGravity(Gravity.CENTER_VERTICAL);
        return l;
    }

    LinearLayout.LayoutParams weight() {
        return new LinearLayout.LayoutParams(0, -2, 1);
    }

    View space(int w, int h) {
        Space s = new Space(ctx);
        s.setLayoutParams(new LinearLayout.LayoutParams(dp(w), dp(h)));
        return s;
    }

    View line() {
        View v = new View(ctx);
        v.setBackgroundColor(0x20ffffff);
        v.setLayoutParams(new LinearLayout.LayoutParams(-1, Math.max(1, dp(.65f))));
        return v;
    }

    TextView text(String s, float size, int color, int weight) {
        TextView t = new TextView(ctx);
        t.setText(s);
        t.setTextColor(color);
        t.setTextSize(size);
        t.setIncludeFontPadding(false);
        t.setTypeface(
                weight >= 800 ? heavy : weight >= 700 ? bold : weight >= 600 ? semibold : regular);
        if (size >= 18) t.setLetterSpacing(-.022f);
        t.setFontFeatureSettings("tnum");
        return t;
    }

    TextView single(String s, float size, int color, int weight) {
        TextView t = text(s, size, color, weight);
        t.setMaxLines(1);
        t.setEllipsize(TextUtils.TruncateAt.END);
        return t;
    }

    void fit(TextView t, int min, int max) {
        t.setAutoSizeTextTypeUniformWithConfiguration(
                min, max, 1, android.util.TypedValue.COMPLEX_UNIT_SP);
    }

    TextView badge(String title, int color) {
        TextView t = single(title, 11, color, 700);
        t.setPadding(dp(9), dp(4), dp(9), dp(4));
        t.setBackground(surface(INSET, 22));
        return t;
    }

    Drawable surface(int type, int radius) {
        return new Surface(type, dp(radius));
    }

    void action(View v, Runnable r) {
        v.setOnClickListener(x -> r.run());
        v.setFocusable(true);
        v.setForeground(new RippleDrawable(ColorStateList.valueOf(0x31c6e8ff), null, mask(20)));
    }

    private Drawable mask(int radius) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(Color.WHITE);
        d.setCornerRadius(dp(radius));
        return d;
    }

    TextView button(int symbol, String title, boolean strong, Runnable r) {
        TextView b = single(title, 14, strong ? LIGHT : ICE, 750);
        b.setGravity(Gravity.CENTER);
        b.setPadding(dp(13), dp(10), dp(13), dp(10));
        b.setMinHeight(dp(48));
        b.setBackground(surface(strong ? BUTTON : INSET, 20));
        if (symbol != 0) {
            b.setCompoundDrawablesWithIntrinsicBounds(
                    new Glyph(symbol, strong ? LIGHT : ICE, 17), null, null, null);
            b.setCompoundDrawablePadding(dp(7));
        }
        action(b, r);
        return b;
    }

    ImageView icon(int which, int size, int color) {
        ImageView i = new ImageView(ctx);
        i.setImageDrawable(new Glyph(which, color, size));
        i.setLayoutParams(new LinearLayout.LayoutParams(dp(size), dp(size)));
        i.setScaleType(ImageView.ScaleType.CENTER);
        return i;
    }

    View tool(int symbol, String label, int color, Runnable r) {
        ImageView i = icon(symbol, 20, color);
        i.setContentDescription(label);
        i.setLayoutParams(new LinearLayout.LayoutParams(dp(46), dp(46)));
        action(i, r);
        return i;
    }

    View tile(int symbol, int color) {
        ImageView i = icon(symbol, 21, color);
        i.setBackground(surface(INSET, 13));
        i.setLayoutParams(new LinearLayout.LayoutParams(dp(40), dp(40)));
        return i;
    }

    LinearLayout pair(String name, String hint) {
        LinearLayout labels = box(false);
        labels.addView(single(name, 16, LIGHT, 750));
        if (hint != null && !hint.isEmpty()) {
            labels.addView(space(1, 3));
            labels.addView(single(hint, 13, MUTED, 600));
        }
        return labels;
    }

    LinearLayout row(View tile, String name, String hint, View end, Runnable r) {
        LinearLayout l = box(true);
        int pad = dp(shortScreen ? 8 : 13);
        l.setPadding(dp(15), pad, dp(13), pad);
        l.setMinimumHeight(dp(shortScreen ? 59 : 74));
        l.setBackground(surface(CARD, 23));
        if (tile != null) {
            l.addView(tile);
            l.addView(space(13, 1));
        }
        l.addView(pair(name, hint), weight());
        if (end != null) {
            l.addView(space(7, 1));
            l.addView(end);
        }
        if (r != null) action(l, r);
        return l;
    }

    private abstract static class Art extends Drawable {
        final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

        @Override
        public void setAlpha(int a) {
            paint.setAlpha(a);
        }

        @Override
        public void setColorFilter(ColorFilter f) {
            paint.setColorFilter(f);
        }

        @Override
        @SuppressWarnings("deprecation")
        public int getOpacity() {
            return PixelFormat.TRANSLUCENT;
        }
    }

    private static void glow(Canvas c, Paint p, float x, float y, float r, int color) {
        p.setShader(new RadialGradient(x, y, r, color, color & 0xffffff, Shader.TileMode.CLAMP));
        c.drawCircle(x, y, r, p);
        p.setShader(null);
    }

    static final class Ambient extends Art {
        boolean on;

        void active(boolean connected) {
            if (on != connected) {
                on = connected;
                invalidateSelf();
            }
        }

        @Override
        public void draw(Canvas c) {
            Rect b = getBounds();
            float w = b.width(), h = b.height(), m = Math.min(w, h);
            c.drawColor(0xff080b11);
            glow(c, paint, .06f * w, .015f * h, .78f * m, 0x9049678d);
            glow(c, paint, .99f * w, .395f * h, .65f * m, 0x7545628a);
            glow(c, paint, .08f * w, .96f * h, .69f * m, on ? 0x9c097969 : 0x5a0e655e);
        }
    }

    private final class Surface extends Art {
        final int type;
        final float radius;

        Surface(int t, float r) {
            type = t;
            radius = r;
        }

        @Override
        public void draw(Canvas c) {
            Rect b = getBounds();
            float x = b.left, y = b.top, w = b.width(), h = b.height();
            if (w <= 0 || h <= 0) return;
            int a = 0x1effffff, z = 0x0affffff;
            switch (type) {
                case HERO:
                    a = 0x2cffffff;
                    z = 0x0effffff;
                    break;
                case SELECTED:
                    a = 0x3441f5cc;
                    z = 0x1523b09e;
                    break;
                case INSET:
                    a = 0x15ffffff;
                    z = 0x0affffff;
                    break;
                case BUTTON:
                    a = 0x46ffffff;
                    z = 0x19ffffff;
                    break;
                case NAV:
                    a = 0x2affffff;
                    z = 0x0effffff;
                    break;
                case SHEET:
                    a = 0xff213044;
                    z = 0xff0c111a;
                    break;
            }
            float stroke = Math.max(1, density * .85f), pad = stroke / 2;
            RectF rect = new RectF(x + pad, y + pad, x + w - pad, y + h - pad);
            paint.setStyle(Paint.Style.FILL);
            paint.setShader(
                    new LinearGradient(x, y, x + w * .52f, y + h, a, z, Shader.TileMode.CLAMP));
            c.drawRoundRect(rect, radius, radius, paint);
            if (type == HERO && Tunnel.active) {
                Path clip = new Path();
                clip.addRoundRect(rect, radius, radius, Path.Direction.CW);
                c.save();
                c.clipPath(clip);
                glow(c, paint, x, y, w * .64f, 0x4121d3bb);
                c.restore();
            }
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(stroke);
            int top =
                    type == INSET
                            ? 0x2cffffff
                            : type == SELECTED
                                    ? 0x955ce8cf
                                    : type == BUTTON ? 0x8affffff : 0x65ffffff;
            paint.setShader(
                    new LinearGradient(
                            x,
                            y,
                            x + w * .10f,
                            y + h,
                            new int[] {top, 0x26ffffff, 0x18ffffff},
                            new float[] {0, .44f, 1},
                            Shader.TileMode.CLAMP));
            c.drawRoundRect(rect, radius, radius, paint);
            paint.setShader(null);
        }
    }

    final class Glyph extends Art {
        final int symbol, size, color;

        Glyph(int s, int col, int dim) {
            symbol = s;
            size = dp(dim);
            color = col;
        }

        public int getIntrinsicWidth() {
            return size;
        }

        public int getIntrinsicHeight() {
            return size;
        }

        private void line(Canvas c, float... xy) {
            Path q = new Path();
            q.moveTo(xy[0], xy[1]);
            for (int i = 2; i < xy.length; i += 2) q.lineTo(xy[i], xy[i + 1]);
            c.drawPath(q, paint);
        }

        public void draw(Canvas c) {
            Rect r = getBounds();
            c.save();
            c.translate(r.left, r.top);
            c.scale(r.width() / 24f, r.height() / 24f);
            Paint p = paint;
            p.setColor(color);
            p.setStrokeWidth(1.85f);
            p.setStyle(Paint.Style.STROKE);
            p.setStrokeCap(Paint.Cap.ROUND);
            p.setStrokeJoin(Paint.Join.ROUND);
            switch (symbol) {
                case HOME:
                    line(
                            c, 3, 10, 12, 2.7f, 21, 10, 21, 21, 15, 21, 15, 14, 9, 14, 9, 21, 3, 21,
                            3, 10);
                    break;
                case SERVERS:
                    for (int i = 0; i < 11; i += 10) {
                        c.drawRoundRect(2.5f, 3.5f + i, 21.5f, 10.5f + i, 2, 2, p);
                        c.drawPoint(6.5f, i + 7, p);
                    }
                    break;
                case SETTINGS:
                    line(c, 2, 7, 5, 7);
                    c.drawCircle(8, 7, 3, p);
                    line(c, 11, 7, 22, 7);
                    line(c, 2, 17, 13, 17);
                    c.drawCircle(16, 17, 3, p);
                    line(c, 19, 17, 22, 17);
                    break;
                case POWER:
                    c.drawArc(3, 3.5f, 21, 21.5f, -50, 280, false, p);
                    line(c, 12, 2, 12, 12);
                    break;
                case COPY:
                    c.drawRoundRect(8, 8, 21, 21, 3, 3, p);
                    line(c, 4, 16, 3, 15, 3, 4, 4, 3, 15, 3, 16, 4);
                    break;
                case SIGNAL:
                    for (int i = 0; i < 4; i++) line(c, 4 + i * 5, 20, 4 + i * 5, 18 - i * 4.5f);
                    break;
                case UP:
                    line(c, 12, 21, 12, 3);
                    line(c, 5, 10, 12, 3, 19, 10);
                    break;
                case DOWN:
                    line(c, 12, 3, 12, 21);
                    line(c, 5, 14, 12, 21, 19, 14);
                    break;
                case GLOBE:
                    c.drawCircle(12, 12, 9.5f, p);
                    c.drawOval(8, 2.5f, 16, 21.5f, p);
                    line(c, 3, 12, 21, 12);
                    break;
                case ROUTE:
                    c.drawCircle(5, 5, 2.5f, p);
                    line(c, 7.5f, 5, 16.5f, 5);
                    c.drawArc(13, 5, 20, 12, -90, 180, false, p);
                    line(c, 16.5f, 12, 7.5f, 12);
                    c.drawArc(4, 12, 11, 19, 90, 180, false, p);
                    line(c, 7.5f, 19, 16.5f, 19);
                    c.drawCircle(19, 19, 2.5f, p);
                    break;
                case APPS:
                    for (int a = 3; a < 16; a += 10)
                        for (int b = 3; b < 16; b += 10)
                            c.drawRoundRect(a, b, a + 7, b + 7, 2, 2, p);
                    break;
                case ARROW:
                    line(c, 9, 6, 15, 12, 9, 18);
                    break;
                case ADD:
                    line(c, 4, 12, 20, 12);
                    line(c, 12, 4, 12, 20);
                    break;
                case SEARCH:
                    c.drawCircle(10, 10, 7, p);
                    line(c, 15, 15, 21, 21);
                    break;
                case CHECK:
                    line(c, 4, 12, 9, 17, 20, 6);
                    break;
                case REFRESH:
                    c.drawArc(3, 3, 21, 21, -45, 302, false, p);
                    line(c, 20, 3, 20, 9, 14, 9);
                    break;
                case TRASH:
                    line(c, 3, 6, 21, 6);
                    line(c, 9, 6, 9, 3, 15, 3, 15, 6);
                    line(c, 5, 7, 6, 21, 18, 21, 19, 7);
                    line(c, 10, 10, 10, 17);
                    line(c, 14, 10, 14, 17);
                    break;
                case BOLT:
                    line(c, 14, 2, 3, 14, 11, 14, 10, 22, 21, 10, 13, 10, 14, 2);
                    break;
                case CLIP:
                    c.drawRoundRect(8, 2, 16, 7, 2, 2, p);
                    line(c, 7, 5, 4, 5, 4, 21, 20, 21, 20, 5, 17, 5);
                    line(c, 9, 12, 15, 12);
                    line(c, 9, 16, 13, 16);
                    break;
                case LINK:
                    c.drawArc(2, 9, 12, 19, 30, 225, false, p);
                    c.drawArc(12, 5, 22, 15, 210, 226, false, p);
                    line(c, 8, 14, 16, 10);
                    break;
                case CLOSE:
                    line(c, 5, 5, 19, 19);
                    line(c, 5, 19, 19, 5);
                    break;
                case SHIELD:
                    line(c, 12, 2, 21, 6, 20, 15, 17, 19, 12, 22, 7, 19, 4, 15, 3, 6, 12, 2);
                    line(c, 8, 12, 11, 15, 16, 9);
                    break;
                case LOG:
                    c.drawRoundRect(2, 4, 22, 20, 3, 3, p);
                    line(c, 6, 9, 9, 12, 6, 15);
                    line(c, 12, 15, 17, 15);
                    break;
                case INFO:
                    c.drawCircle(12, 12, 9, p);
                    line(c, 12, 11, 12, 16);
                    c.drawPoint(12, 7.5f, p);
                    break;
                case PHONE:
                    c.drawRoundRect(5, 2, 19, 22, 3, 3, p);
                    line(c, 11, 18, 13, 18);
                    break;
            }
            c.restore();
        }
    }

    /** A zero reading is flat. Only data reported by the VPN adapter is plotted. */
    final class Chart extends View {
        final int color;
        final double[] history;

        Chart(double[] data, int col) {
            super(ctx);
            color = col;
            history = data;
        }

        @Override
        protected void onDraw(Canvas c) {
            float w = getWidth(), h = getHeight(), floor = h * .78f;
            double max = .05;
            for (double d : history) max = Math.max(max, d);
            Path line = new Path();
            float prev = 0;
            for (int i = 0; i < history.length; i++) {
                float step = w / (history.length - 1),
                        x = step * i,
                        y = floor - (float) (history[i] / max) * h * .66f;
                if (i == 0) line.moveTo(x, y);
                else line.cubicTo(x - step / 2, prev, x - step / 2, y, x, y);
                prev = y;
            }
            Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
            p.setColor(color);
            p.setStyle(Paint.Style.STROKE);
            p.setStrokeWidth(dp(1.35f));
            c.drawPath(line, p);
            line.lineTo(w, h);
            line.lineTo(0, h);
            line.close();
            p.setStyle(Paint.Style.FILL);
            p.setShader(
                    new LinearGradient(
                            0,
                            0,
                            0,
                            h,
                            (color & 0xffffff) | 0x73_000000,
                            color & 0xffffff,
                            Shader.TileMode.CLAMP));
            c.drawPath(line, p);
        }
    }

    LinearLayout metric(boolean down, TextView value, Chart chart) {
        LinearLayout stat = box(false);
        stat.setBackground(surface(CARD, 23));
        stat.setClipToOutline(true);
        stat.setOutlineProvider(
                new ViewOutlineProvider() {
                    public void getOutline(View view, Outline out) {
                        out.setRoundRect(0, 0, view.getWidth(), view.getHeight(), dp(23));
                    }
                });
        LinearLayout labels = box(true);
        labels.addView(icon(down ? DOWN : UP, 16, down ? BLUE : ICE));
        labels.addView(space(6, 1));
        labels.addView(text(down ? "Загрузка" : "Отдача", 13, MUTED, 650));
        labels.setPadding(dp(14), dp(shortScreen ? 9 : 14), 0, dp(shortScreen ? 1 : 4));
        stat.addView(labels);
        LinearLayout values = box(true);
        values.setGravity(Gravity.BOTTOM);
        values.setBaselineAligned(true);
        values.setPadding(dp(15), 0, dp(9), 0);
        values.addView(value);
        values.addView(space(5, 1));
        values.addView(single("Мбит/с", 11, MUTED, 600));
        stat.addView(values);
        stat.addView(chart, -1, dp(shortScreen ? 26 : 46));
        return stat;
    }

    static String speed(double n) {
        return String.format(Locale.US, n < 100 ? "%.1f" : "%.0f", n);
    }
}
