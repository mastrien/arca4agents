import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../theme.dart';
import 'badges.dart';

/// Renderiza um diagrama Mermaid offline no Android via `PlatformView` (`WebView`),
/// com alternância para visualizar o código-fonte e visualização expandida.
class MermaidDiagram extends StatefulWidget {
  final String code;
  final String? label;

  const MermaidDiagram({super.key, required this.code, this.label});

  @override
  State<MermaidDiagram> createState() => _MermaidDiagramState();
}

class _MermaidDiagramState extends State<MermaidDiagram> {
  bool _showCode = false;

  void _openFullscreen() {
    Navigator.of(context).push(MaterialPageRoute<void>(
      fullscreenDialog: true,
      builder: (_) => _MermaidFullscreenPage(code: widget.code, label: widget.label),
    ));
  }

  Widget _buildDiagramSurface(BuildContext context, {required double height}) {
    final c = context.arca;
    final isDark = Theme.of(context).brightness == Brightness.dark;
    if (!kIsWeb && defaultTargetPlatform == TargetPlatform.android) {
      return SizedBox(
        height: height,
        width: double.infinity,
        child: ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: AndroidView(
            key: ValueKey('${widget.code}|$isDark|false'),
            viewType: 'com.mastrien.arca4agents/mermaid_view',
            creationParams: {'code': widget.code, 'isDark': isDark, 'fullscreen': false},
            creationParamsCodec: const StandardMessageCodec(),
            gestureRecognizers: const <Factory<OneSequenceGestureRecognizer>>{
              Factory<HorizontalDragGestureRecognizer>(HorizontalDragGestureRecognizer.new),
            },
          ),
        ),
      );
    }
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: c.ground,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: c.line),
      ),
      child: SelectableText(
        widget.code,
        style: TextStyle(fontFamily: mono, fontSize: 12, color: c.text2),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Container(
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: c.line),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 8, 6, 6),
            child: Row(
              children: [
                KindBadge(text: 'Mermaid', color: c.agent, background: c.agentTint),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    widget.label ?? 'Diagrama',
                    style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                TextButton(
                  onPressed: () => setState(() => _showCode = !_showCode),
                  child: Text(_showCode ? 'Ver diagrama' : 'Ver código'),
                ),
                if (!_showCode && !kIsWeb && defaultTargetPlatform == TargetPlatform.android)
                  IconButton(
                    tooltip: 'Ampliar',
                    icon: const Icon(Icons.open_in_full, size: 18),
                    onPressed: _openFullscreen,
                  ),
              ],
            ),
          ),
          const Divider(height: 1),
          Padding(
            padding: const EdgeInsets.all(10),
            child: _showCode
                ? Container(
                    width: double.infinity,
                    padding: const EdgeInsets.all(10),
                    decoration: BoxDecoration(
                      color: c.ground,
                      borderRadius: BorderRadius.circular(8),
                    ),
                    child: SelectableText(
                      widget.code,
                      style: TextStyle(fontFamily: mono, fontSize: 12, color: c.text2),
                    ),
                  )
                : Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      _buildDiagramSurface(context, height: 240),
                      if (!kIsWeb && defaultTargetPlatform == TargetPlatform.android)
                        Padding(
                          padding: const EdgeInsets.only(top: 6),
                          child: Text(
                            'Deslize na horizontal ou toque em Ampliar',
                            textAlign: TextAlign.center,
                            style: TextStyle(fontSize: 11.5, color: c.muted),
                          ),
                        ),
                    ],
                  ),
          ),
        ],
      ),
    );
  }
}

class _MermaidFullscreenPage extends StatefulWidget {
  final String code;
  final String? label;

  const _MermaidFullscreenPage({required this.code, this.label});

  @override
  State<_MermaidFullscreenPage> createState() => _MermaidFullscreenPageState();
}

class _MermaidFullscreenPageState extends State<_MermaidFullscreenPage> {
  bool _landscape = false;

  @override
  void dispose() {
    SystemChrome.setPreferredOrientations(const []);
    super.dispose();
  }

  void _toggleOrientation() {
    setState(() => _landscape = !_landscape);
    SystemChrome.setPreferredOrientations(
      _landscape
          ? const [DeviceOrientation.landscapeLeft, DeviceOrientation.landscapeRight]
          : const [],
    );
  }

  @override
  Widget build(BuildContext context) {
    final isDark = Theme.of(context).brightness == Brightness.dark;
    return Scaffold(
      appBar: AppBar(
        title: Text(widget.label ?? 'Diagrama Mermaid'),
        actions: [
          IconButton(
            tooltip: _landscape ? 'Voltar orientação' : 'Girar tela',
            icon: const Icon(Icons.screen_rotation),
            onPressed: _toggleOrientation,
          ),
        ],
      ),
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(8),
          child: ClipRRect(
            borderRadius: BorderRadius.circular(8),
            child: AndroidView(
              key: ValueKey('${widget.code}|$isDark|true'),
              viewType: 'com.mastrien.arca4agents/mermaid_view',
              creationParams: {'code': widget.code, 'isDark': isDark, 'fullscreen': true},
              creationParamsCodec: const StandardMessageCodec(),
              gestureRecognizers: const <Factory<OneSequenceGestureRecognizer>>{
                Factory<EagerGestureRecognizer>(EagerGestureRecognizer.new),
              },
            ),
          ),
        ),
      ),
    );
  }
}
