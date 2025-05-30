import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../app/colors.dart';

class CustomTextBox extends StatelessWidget {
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
  final String? font;
  final List<TextInputFormatter> formatters;

  const CustomTextBox({
    super.key,
    required this.controller,
    required this.label,
    this.onChanged,
    this.password = false,
    this.enabled = true,
    this.keyboardType = TextInputType.text,
    this.maxLines = 1,
    this.validator,
    this.icon,
    this.height = 50,
    this.font,
    this.formatters = const [],
  });

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: height,
      child: TextFormField(
        enabled: enabled,
        controller: controller,
        onChanged: onChanged,
        inputFormatters: formatters,
        style: TextStyle(
          fontFamily: font,
          fontSize: 16,
          color: AppColors.darkGray,
          fontWeight: FontWeight.w500,
        ),
        decoration: InputDecoration(
          labelText: label,
          filled: true,
          contentPadding: const EdgeInsets.all(13),
          fillColor: Colors.transparent,
          border: OutlineInputBorder(borderRadius: BorderRadius.circular(8)),
          enabledBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(10),
            borderSide: const BorderSide(
              color: AppColors.lightGreen,
              width: 2.0,
            ),
          ),
          focusedBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(10),
            borderSide: const BorderSide(color: AppColors.green, width: 3.0),
          ),
          labelStyle: const TextStyle(
            fontWeight: FontWeight.w600,
            color: AppColors.darkGreen,
          ),
          iconColor: AppColors.orange,
          icon: icon,
        ),
        obscureText: password,
        maxLines: maxLines,
        keyboardType: keyboardType,
        autovalidateMode:
            validator == null
                ? AutovalidateMode.disabled
                : AutovalidateMode.onUserInteraction,
        validator: validator,
      ),
    );
  }
}
