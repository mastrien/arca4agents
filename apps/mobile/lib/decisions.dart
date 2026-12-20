import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'models.dart';
import 'screens.dart';
import 'store.dart';
import 'theme.dart';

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

  Widget _buildDiagramSurface(BuildContext context, {required double height, bool fullscreen = false}) {
    final c = context.arca;
    final isDark = Theme.of(context).brightness == Brightness.dark;
    if (!kIsWeb && defaultTargetPlatform == TargetPlatform.android) {
      return SizedBox(
        height: height,
        width: double.infinity,
        child: ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: AndroidView(
            key: ValueKey('${widget.code}|$isDark|$fullscreen'),
            viewType: 'com.mastrien.arca4agents/mermaid_view',
            creationParams: {'code': widget.code, 'isDark': isDark, 'fullscreen': fullscreen},
            creationParamsCodec: const StandardMessageCodec(),
            gestureRecognizers: fullscreen
                ? const <Factory<OneSequenceGestureRecognizer>>{
                    Factory<EagerGestureRecognizer>(EagerGestureRecognizer.new),
                  }
                : const <Factory<OneSequenceGestureRecognizer>>{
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
                _KindBadge(text: 'Mermaid', color: c.agent, background: c.agentTint),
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

class DecisionImageAttachment extends StatefulWidget {
  final DecisionAttachmentView attachment;

  const DecisionImageAttachment({super.key, required this.attachment});

  @override
  State<DecisionImageAttachment> createState() => _DecisionImageAttachmentState();
}

class _DecisionImageAttachmentState extends State<DecisionImageAttachment> {
  Uint8List? _bytes;
  bool _invalid = false;

  @override
  void initState() {
    super.initState();
    _decode();
  }

  @override
  void didUpdateWidget(covariant DecisionImageAttachment oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.attachment.dataBase64 != widget.attachment.dataBase64) {
      _decode();
    }
  }

  void _decode() {
    final raw = widget.attachment.dataBase64;
    if (raw == null || raw.isEmpty) {
      _bytes = null;
      _invalid = false;
      return;
    }
    try {
      _bytes = base64Decode(raw);
      _invalid = false;
    } on FormatException {
      _bytes = null;
      _invalid = true;
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final title = widget.attachment.label ?? 'Imagem anexada';
    final bytes = _bytes;
    if (_invalid) {
      return Container(
        padding: const EdgeInsets.all(12),
        decoration: BoxDecoration(
          color: c.attentionTint,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: c.line),
        ),
        child: Text('Imagem inválida: $title', style: TextStyle(fontSize: 13, color: c.attention)),
      );
    }
    if (bytes == null) return const SizedBox.shrink();

    void openLightbox() {
      Navigator.of(context).push(MaterialPageRoute<void>(
        fullscreenDialog: true,
        builder: (_) => Scaffold(
          backgroundColor: Colors.black,
          appBar: AppBar(
            backgroundColor: Colors.black,
            foregroundColor: Colors.white,
            title: Text(title),
          ),
          body: Center(
            child: InteractiveViewer(
              maxScale: 5,
              child: Image.memory(bytes, fit: BoxFit.contain),
            ),
          ),
        ),
      ));
    }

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
                _KindBadge(text: 'Imagem', color: c.attention, background: c.attentionTint),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    title,
                    style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                IconButton(
                  tooltip: 'Ampliar',
                  icon: const Icon(Icons.zoom_in, size: 20),
                  onPressed: openLightbox,
                ),
              ],
            ),
          ),
          const Divider(height: 1),
          InkWell(
            onTap: openLightbox,
            child: Padding(
              padding: const EdgeInsets.all(10),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxHeight: 260),
                child: Image.memory(bytes, fit: BoxFit.contain),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _KindBadge extends StatelessWidget {
  final String text;
  final Color color;
  final Color background;

  const _KindBadge({required this.text, required this.color, required this.background});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
      decoration: BoxDecoration(color: background, borderRadius: BorderRadius.circular(6)),
      child: Text(text, style: TextStyle(fontSize: 11, fontWeight: FontWeight.w600, color: color)),
    );
  }
}

class _StateBadge extends StatelessWidget {
  final String state;

  const _StateBadge({required this.state});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return switch (state) {
      'PENDING' => _KindBadge(text: 'Pendente', color: c.attention, background: c.attentionTint),
      'DECIDED' => _KindBadge(text: 'Decidida', color: c.accent, background: c.accentTint),
      _ => _KindBadge(text: 'Cancelada', color: c.muted, background: c.recessed),
    };
  }
}

/// Lista de decisões com filtros de estado (`Pendentes`, `Resolvidas`, `Todas`) e projeto.
class DecisionsScreen extends StatefulWidget {
  final ArcaStore store;

  const DecisionsScreen({super.key, required this.store});

  @override
  State<DecisionsScreen> createState() => _DecisionsScreenState();
}

class _DecisionsScreenState extends State<DecisionsScreen> {
  String _filter = 'pending'; // 'pending' | 'resolved' | 'all'
  String? _project;
  List<DecisionSummaryView> _items = const [];
  bool _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final list = await widget.store.listDecisions(project: _project, includeAll: _filter != 'pending');
      if (!mounted) return;
      setState(() {
        _items = list;
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _loading = false;
      });
    }
  }

  List<DecisionSummaryView> get _visible {
    if (_filter == 'pending') return _items.where((d) => d.state == 'PENDING').toList();
    if (_filter == 'resolved') return _items.where((d) => d.state != 'PENDING').toList();
    return _items;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final projects = widget.store.board?.projects.where((p) => !p.muted || p.name == _project).toList() ?? const [];
    final items = _visible;

    return Scaffold(
      appBar: AppBar(title: const Text('Decisões')),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 6),
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                children: [
                  for (final entry in const [
                    ('pending', 'Pendentes'),
                    ('resolved', 'Resolvidas'),
                    ('all', 'Todas'),
                  ]) ...[
                    ChoiceChip(
                      label: Text(entry.$2),
                      selected: _filter == entry.$1,
                      onSelected: (_) {
                        setState(() => _filter = entry.$1);
                        _load();
                      },
                    ),
                    const SizedBox(width: 8),
                  ],
                  if (projects.isNotEmpty)
                    DropdownButton<String?>(
                      value: _project,
                      underline: const SizedBox.shrink(),
                      hint: const Text('Projeto'),
                      items: [
                        const DropdownMenuItem<String?>(value: null, child: Text('Todos os projetos')),
                        for (final p in projects) DropdownMenuItem<String?>(value: p.name, child: Text(p.name)),
                      ],
                      onChanged: (value) {
                        setState(() => _project = value);
                        _load();
                      },
                    ),
                ],
              ),
            ),
          ),
          Expanded(
            child: _loading
                ? const Center(child: CircularProgressIndicator())
                : _error != null
                    ? Center(child: Padding(padding: const EdgeInsets.all(24), child: Text(_error!, style: TextStyle(color: c.attention))))
                    : items.isEmpty
                        ? Center(
                            child: Padding(
                              padding: const EdgeInsets.all(24),
                              child: Text(
                                _filter == 'pending'
                                    ? 'Nenhuma decisão pendente.'
                                    : 'Nenhuma decisão encontrada para este filtro.',
                                style: TextStyle(color: c.muted),
                              ),
                            ),
                          )
                        : RefreshIndicator(
                            onRefresh: _load,
                            child: ListView.separated(
                              padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
                              itemCount: items.length,
                              separatorBuilder: (_, _) => const SizedBox(height: 10),
                              itemBuilder: (ctx, i) {
                                final item = items[i];
                                return InkWell(
                                  borderRadius: BorderRadius.circular(14),
                                  onTap: () async {
                                    await Navigator.of(ctx).push(MaterialPageRoute<void>(
                                      builder: (_) => DecisionDetailScreen(store: widget.store, decisionId: item.id),
                                    ));
                                    if (mounted) _load();
                                  },
                                  child: Panel(
                                    child: Column(
                                      crossAxisAlignment: CrossAxisAlignment.start,
                                      children: [
                                        Row(
                                          children: [
                                            _StateBadge(state: item.state),
                                            const SizedBox(width: 8),
                                            Expanded(
                                              child: Text(
                                                item.createdLabel,
                                                textAlign: TextAlign.right,
                                                style: TextStyle(fontSize: 12, color: c.muted),
                                              ),
                                            ),
                                          ],
                                        ),
                                        const SizedBox(height: 8),
                                        Text(item.title, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15)),
                                        const SizedBox(height: 8),
                                        Wrap(
                                          spacing: 6,
                                          runSpacing: 6,
                                          children: [
                                            _KindBadge(
                                              text: item.kind == 'APPROVAL'
                                                  ? 'Aprovação'
                                                  : item.allowMultiple
                                                      ? 'Múltipla'
                                                      : 'Alternativas',
                                              color: c.text2,
                                              background: c.recessed,
                                            ),
                                            if (item.project != null)
                                              _KindBadge(text: '@${item.project}', color: c.text2, background: c.recessed),
                                            if (item.hasMermaid)
                                              _KindBadge(text: 'Mermaid', color: c.agent, background: c.agentTint),
                                            if (item.hasImage)
                                              _KindBadge(text: 'Imagem', color: c.attention, background: c.attentionTint),
                                          ],
                                        ),
                                      ],
                                    ),
                                  ),
                                );
                              },
                            ),
                          ),
          ),
        ],
      ),
    );
  }
}

/// Tela de detalhes e resposta para uma decisão (alternativas, aprovação, anexos e histórico ADR).
class DecisionDetailScreen extends StatefulWidget {
  final ArcaStore store;
  final int decisionId;

  const DecisionDetailScreen({super.key, required this.store, required this.decisionId});

  @override
  State<DecisionDetailScreen> createState() => _DecisionDetailScreenState();
}

class _DecisionDetailScreenState extends State<DecisionDetailScreen> {
  DecisionView? _detail;
  bool _loading = true;
  bool _saving = false;
  bool _editing = false;
  String? _error;
  final List<String> _selected = [];
  final TextEditingController _notesController = TextEditingController();

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void didUpdateWidget(covariant DecisionDetailScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.decisionId != widget.decisionId) {
      _load();
    }
  }

  @override
  void dispose() {
    _notesController.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final d = await widget.store.getDecision(widget.decisionId);
      if (!mounted) return;
      setState(() {
        _detail = d;
        _selected
          ..clear()
          ..addAll(d.selectedOptions);
        _notesController.text = d.notes ?? '';
        _editing = false;
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _loading = false;
      });
    }
  }

  void _toggleOption(DecisionOption opt, bool allowMultiple) {
    setState(() {
      if (allowMultiple) {
        if (_selected.contains(opt.id)) {
          _selected.remove(opt.id);
        } else {
          _selected.add(opt.id);
        }
      } else {
        if (_selected.contains(opt.id)) {
          _selected.clear();
        } else {
          _selected
            ..clear()
            ..add(opt.id);
        }
      }
    });
  }

  Future<void> _resolve({bool? approved}) async {
    final d = _detail;
    if (d == null) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final notes = _notesController.text.trim();
      final updated = await widget.store.resolveDecision(
        d.id,
        selectedOptions: d.kind == 'ALTERNATIVES' ? List<String>.from(_selected) : const [],
        approved: d.kind == 'APPROVAL' ? approved : null,
        notes: notes.isEmpty ? null : notes,
      );
      if (!mounted) return;
      setState(() {
        _detail = updated;
        _selected
          ..clear()
          ..addAll(updated.selectedOptions);
        _notesController.text = updated.notes ?? '';
        _editing = false;
        _saving = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _saving = false;
      });
    }
  }

  Future<void> _reopen() async {
    final d = _detail;
    if (d == null) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final updated = await widget.store.reopenDecision(d.id);
      if (!mounted) return;
      setState(() {
        _detail = updated;
        _selected.clear();
        _notesController.clear();
        _editing = false;
        _saving = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _saving = false;
      });
    }
  }

  String _optionLabel(DecisionView d, String optId) {
    for (final o in d.options) {
      if (o.id == optId) return o.label;
    }
    return optId;
  }

  Future<void> _confirmDelete() async {
    final d = _detail;
    if (d == null) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Excluir decisão?'),
        content: const Text('A decisão e seus anexos serão removidos deste aparelho e na próxima sincronização.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancelar')),
          FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Excluir')),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    final ok = await widget.store.deleteDecision(d.id);
    if (ok && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final d = _detail;
    final showForm = d != null && (d.state == 'PENDING' || (d.state == 'DECIDED' && _editing));

    return Scaffold(
      appBar: AppBar(
        title: const Text('Decisão'),
        actions: [
          if (d != null)
            IconButton(
              tooltip: 'Excluir',
              icon: const Icon(Icons.delete_outline),
              onPressed: _saving ? null : _confirmDelete,
            ),
        ],
      ),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : d == null
              ? Center(child: Text(_error ?? 'Decisão não encontrada.', style: TextStyle(color: c.muted)))
              : ListView(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 32),
                  children: [
                    if (_error != null)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 12),
                        child: Panel(
                          color: c.attentionTint,
                          border: c.attentionTint,
                          child: Text(_error!, style: TextStyle(color: c.attention)),
                        ),
                      ),
                    Wrap(
                      spacing: 8,
                      runSpacing: 6,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        _StateBadge(state: d.state),
                        _KindBadge(
                          text: d.kind == 'APPROVAL'
                              ? 'Aprovar ou rejeitar'
                              : d.allowMultiple
                                  ? 'Múltipla escolha'
                                  : 'Escolha única',
                          color: c.text2,
                          background: c.recessed,
                        ),
                        if (d.project != null)
                          _KindBadge(text: '@${d.project}', color: c.text2, background: c.recessed),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Text(d.title, style: const TextStyle(fontSize: 20, fontWeight: FontWeight.w700)),
                    const SizedBox(height: 6),
                    Text(
                      'Aberta por ${d.agent ?? d.createdBy} · ${d.createdLabel}'
                      '${d.decidedLabel != null ? ' · respondida ${d.decidedLabel}' : ''}'
                      '${d.taskId != null ? ' · tarefa #${d.taskId}' : ''}',
                      style: TextStyle(fontSize: 12.5, color: c.muted),
                    ),
                    if (d.context != null && d.context!.isNotEmpty) ...[
                      const SizedBox(height: 16),
                      Panel(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text('CONTEXTO', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: c.muted)),
                            const SizedBox(height: 6),
                            Text(d.context!, style: TextStyle(fontSize: 14, color: c.text2, height: 1.45)),
                          ],
                        ),
                      ),
                    ],
                    if (d.attachments.isNotEmpty) ...[
                      const SizedBox(height: 16),
                      SectionTitle('Anexos · ${d.attachments.length}'),
                      for (final att in d.attachments) ...[
                        if (att.kind == 'MERMAID' && att.contentText != null)
                          MermaidDiagram(code: att.contentText!, label: att.label)
                        else if (att.kind == 'IMAGE')
                          DecisionImageAttachment(attachment: att),
                        const SizedBox(height: 10),
                      ],
                    ],
                    if (d.state == 'DECIDED' && !_editing) ...[
                      const SizedBox(height: 16),
                      Panel(
                        color: c.accentTint,
                        border: c.accentLine,
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            Text('DECISÃO REGISTRADA', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: c.accent)),
                            const SizedBox(height: 8),
                            if (d.kind == 'APPROVAL')
                              Text(
                                d.approved == true ? 'Aprovada' : 'Rejeitada',
                                style: TextStyle(
                                  fontSize: 17,
                                  fontWeight: FontWeight.w700,
                                  color: d.approved == true ? c.ok : const Color(0xFFA3261F),
                                ),
                              )
                            else if (d.selectedOptions.isNotEmpty)
                              for (final optId in d.selectedOptions)
                                Padding(
                                  padding: const EdgeInsets.only(bottom: 4),
                                  child: Text(
                                    '• ${_optionLabel(d, optId)}',
                                    style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w600),
                                  ),
                                )
                            else
                              Text('Resposta livre via anotações', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: c.accent)),
                            if (d.notes != null && d.notes!.isNotEmpty) ...[
                              const SizedBox(height: 8),
                              Container(
                                padding: const EdgeInsets.all(10),
                                decoration: BoxDecoration(color: c.surface, borderRadius: BorderRadius.circular(8)),
                                child: Text(d.notes!, style: TextStyle(color: c.text2)),
                              ),
                            ],
                            const SizedBox(height: 12),
                            Row(
                              children: [
                                Expanded(
                                  child: OutlinedButton(
                                    onPressed: _saving
                                        ? null
                                        : () => setState(() {
                                              _selected
                                                ..clear()
                                                ..addAll(d.selectedOptions);
                                              _notesController.text = d.notes ?? '';
                                              _editing = true;
                                            }),
                                    child: const Text('Editar decisão'),
                                  ),
                                ),
                                const SizedBox(width: 8),
                                Expanded(
                                  child: OutlinedButton(
                                    onPressed: _saving ? null : _reopen,
                                    child: const Text('Reabrir'),
                                  ),
                                ),
                              ],
                            ),
                          ],
                        ),
                      ),
                    ],
                    if (d.state == 'CANCELLED') ...[
                      const SizedBox(height: 16),
                      Panel(
                        color: c.recessed,
                        child: Text('Esta decisão foi cancelada pelo agente.', style: TextStyle(color: c.muted)),
                      ),
                    ],
                    if (showForm) ...[
                      const SizedBox(height: 16),
                      if (d.kind == 'ALTERNATIVES') ...[
                        SectionTitle(
                          d.allowMultiple ? 'Alternativas (múltipla escolha)' : 'Alternativas (escolha única ou anotações)',
                        ),
                        for (final opt in d.options) ...[
                          InkWell(
                            borderRadius: BorderRadius.circular(12),
                            onTap: _saving ? null : () => _toggleOption(opt, d.allowMultiple),
                            child: Panel(
                              color: _selected.contains(opt.id) ? c.accentTint : c.surface,
                              border: _selected.contains(opt.id) ? c.accent : c.line,
                              child: Row(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Icon(
                                    d.allowMultiple
                                        ? (_selected.contains(opt.id) ? Icons.check_box : Icons.check_box_outline_blank)
                                        : (_selected.contains(opt.id) ? Icons.radio_button_checked : Icons.radio_button_off),
                                    color: _selected.contains(opt.id) ? c.accent : c.muted,
                                    size: 20,
                                  ),
                                  const SizedBox(width: 10),
                                  Expanded(
                                    child: Column(
                                      crossAxisAlignment: CrossAxisAlignment.start,
                                      children: [
                                        Row(
                                          children: [
                                            Expanded(
                                              child: Text(opt.label, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15)),
                                            ),
                                            if (opt.recommended)
                                              _KindBadge(text: 'Recomendada', color: c.accent, background: c.accentTint),
                                          ],
                                        ),
                                        if (opt.description != null && opt.description!.isNotEmpty) ...[
                                          const SizedBox(height: 4),
                                          Text(opt.description!, style: TextStyle(fontSize: 13, color: c.muted)),
                                        ],
                                      ],
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ),
                          const SizedBox(height: 8),
                        ],
                      ],
                      const SizedBox(height: 8),
                      TextField(
                        controller: _notesController,
                        maxLines: 4,
                        minLines: 3,
                        decoration: InputDecoration(
                          labelText: 'Anotações',
                          hintText: d.kind == 'ALTERNATIVES'
                              ? 'Justificativa ou resposta alternativa livre…'
                              : 'Observações opcionais para o agente…',
                          border: const OutlineInputBorder(),
                        ),
                      ),
                      const SizedBox(height: 14),
                      if (d.kind == 'APPROVAL')
                        Row(
                          children: [
                            Expanded(
                              child: OutlinedButton(
                                onPressed: _saving ? null : () => _resolve(approved: false),
                                child: const Text('Rejeitar'),
                              ),
                            ),
                            const SizedBox(width: 10),
                            Expanded(
                              child: FilledButton(
                                onPressed: _saving ? null : () => _resolve(approved: true),
                                child: const Text('Aprovar'),
                              ),
                            ),
                          ],
                        )
                      else
                        ListenableBuilder(
                          listenable: _notesController,
                          builder: (_, _) {
                            final canSubmit = _selected.isNotEmpty || _notesController.text.trim().isNotEmpty;
                            return FilledButton(
                              onPressed: (_saving || !canSubmit) ? null : () => _resolve(),
                              child: const Text('Registrar decisão'),
                            );
                          },
                        ),
                      if (_editing) ...[
                        const SizedBox(height: 8),
                        TextButton(
                          onPressed: _saving ? null : () => setState(() => _editing = false),
                          child: const Text('Cancelar edição'),
                        ),
                      ],
                    ],
                  ],
                ),
    );
  }
}
