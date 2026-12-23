using System;
using System.Diagnostics;
using System.Drawing;
using System.Reflection;
using System.Windows.Forms;

[assembly: AssemblyTitle("Playmark Session")]
[assembly: AssemblyProduct("Playmark")]
[assembly: AssemblyVersion("1.6.0.0")]

internal static class Session {
    [STAThread]
    private static void Main(string[] args) {
        if (!Console.IsInputRedirected || !Console.IsOutputRedirected) return;
        if (args.Length == 3 && args[0] == "-game" && (args[1] == "tf" || args[1] == "hl2"))
            args = new string[] { args[2] };
        if (args.Length != 1) return;
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        using (Form window = new Form())
        using (Timer update = new Timer())
        using (Font body = new Font("Segoe UI", 10f))
        using (Font heading = new Font("Segoe UI", 15f, FontStyle.Bold)) {
            window.Text = args[0];
            window.Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
            window.StartPosition = FormStartPosition.CenterScreen;
            window.FormBorderStyle = FormBorderStyle.FixedSingle;
            window.MaximizeBox = false;
            window.Font = body;
            window.ClientSize = new Size(422, 202);
            window.BackColor = Color.FromArgb(22, 25, 29);
            window.ForeColor = Color.WhiteSmoke;
            Color mint = Color.FromArgb(79, 227, 192);
            var clock = new Label { Text = "00:00:00", Location = new Point(22, 157),
                Size = new Size(210, 32), TextAlign = ContentAlignment.MiddleLeft, ForeColor = mint };
            var close = new Button { Text = "End session", Location = new Point(264, 151),
                Size = new Size(134, 36), FlatStyle = FlatStyle.Flat, BackColor = mint,
                ForeColor = Color.FromArgb(12, 37, 32) };
            close.FlatAppearance.BorderSize = 0;
            close.Click += delegate { window.Close(); };
            window.CancelButton = close;
            window.Controls.AddRange(new Control[] {
                new Label { Text = "PLAYMARK   /   PID " + Process.GetCurrentProcess().Id, ForeColor = mint, AutoSize = true, Location = new Point(21, 18) },
                new Label { Text = args[0], Font = heading, AutoEllipsis = true, UseMnemonic = false,
                    Location = new Point(19, 46), Size = new Size(380, 38) },
                new Label { Text = "Minimize to keep this session running. Closing this window stops the Playmark process.",
                    Location = new Point(21, 90), Size = new Size(380, 56), ForeColor = Color.LightGray },
                clock, close
            });
            var elapsed = Stopwatch.StartNew();
            update.Interval = 500;
            update.Tick += delegate {
                TimeSpan t = elapsed.Elapsed;
                clock.Text = String.Format("{0:00}:{1:00}:{2:00}", (int)t.TotalHours, t.Minutes, t.Seconds);
            };
            window.Shown += delegate {
                // The parent keeps the input pipe open for exactly one session.
                // EOF also closes this window if Playmark exits unexpectedly.
                var watch = new System.Threading.Thread(delegate() {
                    try { Console.OpenStandardInput().ReadByte(); } catch (System.IO.IOException) {}
                    try { window.BeginInvoke(new Action(window.Close)); } catch (InvalidOperationException) {}
                });
                watch.IsBackground = true;
                watch.Start();
                update.Start();
                using (var channel = Console.OpenStandardOutput()) {
                    channel.WriteByte(1);
                    channel.Flush();
                }
            };
            Application.Run(window);
        }
    }
}
