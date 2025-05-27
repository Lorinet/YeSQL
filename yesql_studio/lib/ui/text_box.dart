import 'package:flutter/material.dart';

import '../app/colors.dart';

class TextBox extends StatelessWidget {
  final TextEditingController controller;
  final String label;
  final bool password;
  final bool enabled;
  final int maxLines;
  final TextInputType keyboardType;
  final String? Function(String?)? validator;
  final ValueChanged<String>? onChanged;
  final Widget? icon;
  final double height;

  const TextBox(
      {super.key,
      required this.controller,
      required this.label,
      this.onChanged,
      this.password = false,
      this.enabled = true,
      this.keyboardType = TextInputType.text,
      this.maxLines = 1,
      this.validator,
      this.icon,
      this.height = 50});

  @override
  Widget build(BuildContext context) {
    return SizedBox(
        height: height,
        child: TextFormField(
          enabled: enabled,
          controller: controller,
          onChanged: onChanged,
          style: const TextStyle(
              fontSize: 16,
              color: AppColors.background,
              fontWeight: FontWeight.w500),
          decoration: InputDecoration(
              labelText: label,
              filled: true,
              contentPadding: const EdgeInsets.all(13),
              fillColor: Colors.transparent,
              border:
                  OutlineInputBorder(borderRadius: BorderRadius.circular(8)),
              enabledBorder: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(10),
                  borderSide:
                      const BorderSide(color: AppColors.green, width: 1.5)),
              focusedBorder: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(10),
                  borderSide: const BorderSide(
                      color: AppColors.background, width: 2.0)),
              labelStyle: const TextStyle(fontWeight: FontWeight.w500),
              iconColor: AppColors.orange,
              icon: icon),
          obscureText: password,
          maxLines: maxLines,
          keyboardType: keyboardType,
          autovalidateMode: validator == null
              ? AutovalidateMode.disabled
              : AutovalidateMode.onUserInteraction,
          validator: validator,
        ));
  }
}
