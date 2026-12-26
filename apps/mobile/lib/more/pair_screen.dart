import 'dart:io';

import 'package:flutter/material.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';

class PeerCard extends StatelessWidget {
  final ArcaStore store;
  final Peer peer;
  const PeerCard({super.key, required this.store, required this.peer});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Panel(
      padding: const EdgeInsets.fromLTRB(16, 10, 8, 10),
      child: Row(children: [
        Icon(Icons.desktop_windows_outlined, color: c.text2),
        const SizedBox(width: 12),
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(peer.name, style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w500)),
            Text(store.lastSyncOk == false ? 'sem conexão agora · ${peer.lastSyncedLabel}' : peer.lastSyncedLabel, style: TextStyle(fontSize: 13, color: c.muted)),
          ]),
        ),
        TextButton(
          style: TextButton.styleFrom(backgroundColor: c.accentTint, foregroundColor: c.accent, minimumSize: const Size(44, 44)),
          onPressed: store.syncing ? null : () => store.sync(),
          child: Text(store.syncing ? '…' : 'Agora', style: const TextStyle(fontWeight: FontWeight.w600)),
        ),
        PopupMenuButton<String>(
          tooltip: 'Opções',
          onSelected: (_) => store.unpair(peer.device),
          itemBuilder: (_) => [const PopupMenuItem(value: 'unpair', child: Text('Desparear'))],
        ),
      ]),
    );
  }
}

void openPair(BuildContext context, ArcaStore store) {
  Navigator.push(context, MaterialPageRoute(builder: (_) => PairScreen(store: store)));
}

class PairScreen extends StatefulWidget {
  final ArcaStore store;
  const PairScreen({super.key, required this.store});

  @override
  State<PairScreen> createState() => _PairScreenState();
}

class _PairScreenState extends State<PairScreen> {
  bool _busy = false;

  Future<void> _pair(String code) async {
    if (_busy) return;
    setState(() => _busy = true);
    final ok = await widget.store.pair(code);
    if (!mounted) return;
    setState(() => _busy = false);
    if (ok) {
      ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Pareado. A sincronização agora é automática.')));
      Navigator.pop(context);
    }
  }

  Future<void> _paste() async {
    final code = TextEditingController();
    final ok = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Código de pareamento'),
        content: TextField(controller: code, maxLines: 4, decoration: const InputDecoration(hintText: 'Cole o código mostrado no PC')),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context, false), child: const Text('Cancelar')),
          FilledButton(onPressed: () => Navigator.pop(context, true), child: const Text('Parear')),
        ],
      ),
    );
    if (ok == true) await _pair(code.text);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final store = widget.store;
    return Scaffold(
      body: SafeArea(
        child: ListenableBuilder(
          listenable: store,
          builder: (context, _) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            const ScreenHeader('Parear com o PC', back: true),
            Expanded(
              child: ListView(padding: const EdgeInsets.fromLTRB(16, 8, 16, 24), children: [
                ClipRRect(
                  borderRadius: BorderRadius.circular(20),
                  child: Container(
                    height: 340,
                    color: const Color(0xFF1B1F1D),
                    child: Stack(alignment: Alignment.center, children: [
                      if (Platform.isAndroid && !_busy)
                        MobileScanner(
                          onDetect: (capture) {
                            final value = capture.barcodes.map((b) => b.rawValue).whereType<String>().where((v) => v.contains('"arca"')).firstOrNull;
                            if (value != null) _pair(value);
                          },
                        )
                      else if (!_busy)
                        const Text('A câmera só funciona no celular.', style: TextStyle(color: Color(0xFFE6E8E3))),
                      if (_busy) const CircularProgressIndicator(color: Colors.white),
                      const IgnorePointer(child: SizedBox(width: 210, height: 210, child: CustomPaint(painter: _ViewfinderPainter()))),
                    ]),
                  ),
                ),
                const SizedBox(height: 16),
                Text.rich(
                  TextSpan(children: [
                    const TextSpan(text: 'No PC, abra o Arca4agents › '),
                    TextSpan(text: 'Sincronização', style: TextStyle(fontWeight: FontWeight.w600, color: c.text)),
                    const TextSpan(text: ' e aponte a câmera para o QR code. Os dois precisam estar no mesmo Wi-Fi.'),
                  ]),
                  style: TextStyle(fontSize: 15, height: 1.45, color: c.text2),
                ),
                const SizedBox(height: 16),
                OutlinedButton.icon(onPressed: _busy ? null : _paste, icon: const Icon(Icons.content_paste, size: 18), label: const Text('Colar código')),
                if (store.error != null)
                  Padding(padding: const EdgeInsets.only(top: 12), child: Text(store.error!, style: TextStyle(color: c.attention))),
                if (store.peers.isNotEmpty) ...[
                  const SizedBox(height: 24),
                  const SectionTitle('Pareado com'),
                  for (final peer in store.peers) PeerCard(store: store, peer: peer),
                ],
              ]),
            ),
          ]),
        ),
      ),
    );
  }
}

/// Os quatro cantos da mira da câmera.
class _ViewfinderPainter extends CustomPainter {
  const _ViewfinderPainter();

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = Colors.white
      ..strokeWidth = 4
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round;
    const arm = 34.0;
    final w = size.width, h = size.height;
    for (final (x, y, dx, dy) in [(0.0, 0.0, 1.0, 1.0), (w, 0.0, -1.0, 1.0), (0.0, h, 1.0, -1.0), (w, h, -1.0, -1.0)]) {
      canvas.drawPath(
        Path()
          ..moveTo(x, y + dy * arm)
          ..lineTo(x, y)
          ..lineTo(x + dx * arm, y),
        paint,
      );
    }
  }

  @override
  bool shouldRepaint(covariant CustomPainter oldDelegate) => false;
}
