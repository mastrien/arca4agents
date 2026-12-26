import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../models.dart';
import '../theme.dart';
import 'badges.dart';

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
                KindBadge(text: 'Imagem', color: c.attention, background: c.attentionTint),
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
