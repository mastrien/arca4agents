import 'package:flutter/material.dart';
import 'package:url_launcher/url_launcher.dart';

import 'models.dart';
import 'screens.dart';
import 'store.dart';
import 'theme.dart';
import 'updater.dart';

const _releasesUrl = 'https://github.com/mastrien/arca4agents/releases';

void openChangelog(
  BuildContext context,
  ArcaStore store, {
  AppUpdate? availableUpdate,
  VoidCallback? onInstallUpdate,
}) {
  Navigator.push(
    context,
    MaterialPageRoute(
      builder: (_) => ChangelogScreen(
        store: store,
        availableUpdate: availableUpdate,
        onInstallUpdate: onInstallUpdate,
      ),
    ),
  );
}

bool _isNewerVersion(String candidate, String reference) {
  List<int> parts(String v) => v.trim().replaceFirst(RegExp(r'^[vV]'), '').split('-').first.split('.').map((p) => int.tryParse(p) ?? 0).toList();
  final a = parts(candidate);
  final b = parts(reference);
  if (a.length < 3 || b.length < 3) return false;
  for (var i = 0; i < 3; i++) {
    if (a[i] != b[i]) return a[i] > b[i];
  }
  return false;
}

String _formatIsoDate(String iso) {
  final parts = iso.substring(0, iso.length >= 10 ? 10 : iso.length).split('-');
  return parts.length == 3 ? '${parts[2]}/${parts[1]}/${parts[0]}' : iso;
}

class ChangelogScreen extends StatefulWidget {
  final ArcaStore store;
  final AppUpdate? availableUpdate;
  final VoidCallback? onInstallUpdate;
  final ChangelogView? initialData;

  const ChangelogScreen({
    super.key,
    required this.store,
    this.availableUpdate,
    this.onInstallUpdate,
    this.initialData,
  });

  @override
  State<ChangelogScreen> createState() => _ChangelogScreenState();
}

class _ChangelogScreenState extends State<ChangelogScreen> {
  ChangelogView? _data;
  String? _seenBeforeOpen;
  String? _error;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    if (widget.initialData != null) {
      _data = widget.initialData;
      _seenBeforeOpen = widget.initialData!.seenVersion;
      _loading = false;
    } else {
      _load();
    }
  }

  Future<void> _load() async {
    try {
      final view = await widget.store.changelog();
      if (!mounted) return;
      setState(() {
        _data = view;
        _seenBeforeOpen = view.seenVersion;
        _loading = false;
      });
      if (view.hasUnread) {
        try {
          await widget.store.markChangelogSeen(view.currentVersion);
        } catch (_) {}
      }
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _loading = false;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Scaffold(
      body: SafeArea(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            const ScreenHeader('Novidades', back: true),
            Expanded(
              child: _loading
                  ? const Center(child: CircularProgressIndicator())
                  : _error != null
                      ? Center(
                          child: Padding(
                            padding: const EdgeInsets.all(24),
                            child: Text(_error!, style: TextStyle(color: c.attention), textAlign: TextAlign.center),
                          ),
                        )
                      : _buildList(context, _data!),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildList(BuildContext context, ChangelogView view) {
    final c = context.arca;
    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 4, 16, 24),
      children: [
        if (widget.availableUpdate != null) ...[
          _UpdateCard(
            update: widget.availableUpdate!,
            onInstall: widget.onInstallUpdate == null
                ? null
                : () {
                    Navigator.pop(context);
                    widget.onInstallUpdate!();
                  },
          ),
          const SizedBox(height: 12),
        ],
        if (view.releases.isEmpty)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 32),
            child: Text('Nenhuma nota de versão registrada ainda.', textAlign: TextAlign.center, style: TextStyle(color: c.muted)),
          )
        else
          for (final entry in view.releases) ...[
            _ReleaseCard(
              entry: entry,
              isCurrent: !entry.unreleased && entry.version == view.currentVersion,
              isNew: !entry.unreleased &&
                  _seenBeforeOpen != null &&
                  _isNewerVersion(entry.version, _seenBeforeOpen!) &&
                  !_isNewerVersion(entry.version, view.currentVersion),
            ),
            const SizedBox(height: 10),
          ],
        const SizedBox(height: 6),
        OutlinedButton.icon(
          onPressed: () => launchUrl(Uri.parse(_releasesUrl), mode: LaunchMode.externalApplication),
          icon: const Icon(Icons.open_in_new, size: 18),
          label: const Text('Ver releases no GitHub'),
        ),
      ],
    );
  }
}

class _UpdateCard extends StatelessWidget {
  final AppUpdate update;
  final VoidCallback? onInstall;

  const _UpdateCard({required this.update, this.onInstall});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Container(
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: c.accentTint,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: c.accentLine),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            'Nova versão v${update.version} disponível',
            style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: c.accent),
          ),
          if (update.body != null) ...[
            const SizedBox(height: 6),
            Text(update.body!, style: TextStyle(fontSize: 13, color: c.text2, height: 1.4)),
          ],
          if (onInstall != null) ...[
            const SizedBox(height: 10),
            FilledButton(onPressed: onInstall, child: const Text('Atualizar agora')),
          ],
        ],
      ),
    );
  }
}

class _ReleaseCard extends StatelessWidget {
  final ReleaseEntry entry;
  final bool isCurrent;
  final bool isNew;

  const _ReleaseCard({required this.entry, required this.isCurrent, required this.isNew});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Container(
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: isCurrent ? Color.alphaBlend(c.accentTint.withValues(alpha: 0.35), c.surface) : c.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: isCurrent ? c.accentLine : c.line),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Text(entry.label, style: TextStyle(fontFamily: mono, fontSize: 15, fontWeight: FontWeight.w600, color: c.text)),
              const SizedBox(width: 8),
              if (entry.unreleased)
                _Badge(label: 'em breve', fg: c.muted, bg: c.lineSoft, border: c.line)
              else if (isCurrent)
                _Badge(label: 'atual', fg: c.accent, bg: c.accentTint, border: c.accentLine)
              else if (isNew)
                _Badge(label: 'novo', fg: c.attention, bg: c.attentionTint, border: c.attentionTint),
              const Spacer(),
              if (entry.date != null)
                Text(_formatIsoDate(entry.date!), style: TextStyle(fontFamily: mono, fontSize: 12, color: c.muted)),
            ],
          ),
          const SizedBox(height: 10),
          for (var i = 0; i < entry.items.length; i++) ...[
            if (i > 0) const SizedBox(height: 6),
            _ChangelogLine(item: entry.items[i]),
          ],
        ],
      ),
    );
  }
}

class _Badge extends StatelessWidget {
  final String label;
  final Color fg;
  final Color bg;
  final Color border;

  const _Badge({required this.label, required this.fg, required this.bg, required this.border});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
      decoration: BoxDecoration(
        color: bg,
        borderRadius: BorderRadius.circular(99),
        border: Border.all(color: border),
      ),
      child: Text(label, style: TextStyle(fontSize: 11, fontWeight: FontWeight.w600, color: fg)),
    );
  }
}

class _ChangelogLine extends StatelessWidget {
  final ChangelogItem item;

  const _ChangelogLine({required this.item});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final baseStyle = TextStyle(fontSize: 13.5, height: 1.4, color: c.text2);
    final spans = <InlineSpan>[
      TextSpan(text: '•  ', style: TextStyle(color: c.muted, fontWeight: FontWeight.w600)),
      if (item.lead != null) TextSpan(text: '${item.lead}: ', style: TextStyle(color: c.text, fontWeight: FontWeight.w600)),
      ..._inlineCodeSpans(item.text, c),
    ];
    return Text.rich(TextSpan(style: baseStyle, children: spans));
  }

  List<InlineSpan> _inlineCodeSpans(String text, ArcaColors c) {
    final regex = RegExp(r'`([^`]+)`');
    final spans = <InlineSpan>[];
    var start = 0;
    for (final match in regex.allMatches(text)) {
      if (match.start > start) {
        spans.add(TextSpan(text: text.substring(start, match.start)));
      }
      spans.add(
        TextSpan(
          text: match.group(1),
          style: TextStyle(fontFamily: mono, fontSize: 12.5, color: c.text, backgroundColor: c.lineSoft),
        ),
      );
      start = match.end;
    }
    if (start < text.length) {
      spans.add(TextSpan(text: text.substring(start)));
    }
    return spans;
  }
}
